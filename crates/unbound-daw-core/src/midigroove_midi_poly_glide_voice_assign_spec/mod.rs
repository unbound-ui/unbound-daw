use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_PITCH: u8 = 127;
const MIN_VOICES: usize = 1;
const MAX_VOICES: usize = 64;
const MAX_CHORD_NOTES: usize = 64;
const MAX_GLIDE_INTERVAL_SEMITONES: u8 = 48;
const MAX_RELEASE_TAIL_TICKS: u64 = 15_360;
const DEFAULT_GLIDE_TIME_TICKS: u64 = 120;
const DEFAULT_RELEASE_TAIL_TICKS: u64 = 480;
const DEFAULT_VOICE_CAPACITY: usize = 8;
const DEFAULT_MAX_GLIDE_SEMITONES: u8 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolyGlideAssignError {
    InvalidVoiceCapacity {
        capacity: usize,
        min: usize,
        max: usize,
    },
    InvalidMidiPitch {
        pitch: u8,
    },
    InvalidGlideInterval {
        semitones: u8,
        max: u8,
    },
    InvalidReleaseTailTicks {
        ticks: u64,
        max: u64,
    },
    InvalidTickOrder {
        current_tick: u64,
        previous_tick: u64,
    },
    TooManyNotes {
        count: usize,
        max: usize,
    },
    DuplicateActiveNoteId {
        note_id: u64,
    },
    VoiceIdOutOfRange {
        voice_id: usize,
        capacity: usize,
    },
    NoAvailableVoice {
        note_id: u64,
        tick: u64,
    },
    ActiveNoteNotFound {
        note_id: u64,
    },
}

impl fmt::Display for PolyGlideAssignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVoiceCapacity { capacity, min, max } => {
                write!(f, "声部容量无效：{capacity}，允许范围为 {min}..={max}")
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(f, "MIDI 音高越界：{pitch}，有效范围为 0..={MAX_MIDI_PITCH}")
            }
            Self::InvalidGlideInterval { semitones, max } => {
                write!(f, "最大滑音半音程无效：{semitones}，允许范围为 0..={max}")
            }
            Self::InvalidReleaseTailTicks { ticks, max } => {
                write!(f, "释放尾音时长越界：{ticks} ticks，允许上限为 {max} ticks")
            }
            Self::InvalidTickOrder {
                current_tick,
                previous_tick,
            } => {
                write!(
                    f,
                    "时间刻回退：当前 tick 为 {current_tick}，不能早于先前 tick {previous_tick}"
                )
            }
            Self::TooManyNotes { count, max } => {
                write!(f, "批量音符数量超限：{count}，允许上限为 {max}")
            }
            Self::DuplicateActiveNoteId { note_id } => {
                write!(f, "检测到重复的活跃音符标识：{note_id}")
            }
            Self::VoiceIdOutOfRange { voice_id, capacity } => {
                write!(f, "声部编号越界：{voice_id}，当前总容量为 {capacity}")
            }
            Self::NoAvailableVoice { note_id, tick } => {
                write!(
                    f,
                    "在 tick {tick} 为音符 {note_id} 分配声部失败：无可用声部且禁止抢占活跃声部"
                )
            }
            Self::ActiveNoteNotFound { note_id } => {
                write!(f, "未找到活跃音符标识：{note_id}")
            }
        }
    }
}

impl Error for PolyGlideAssignError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceState {
    Idle,
    Active,
    Releasing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlidePairingMode {
    NearestPitch,
    MinimumTotalSemitoneCost,
    PreferSamePitchThenNearest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    OldestReleasingThenLowestPitch,
    LowestSemitoneDistance,
    OldestActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseRecycleRule {
    ImmediateOnZeroTail,
    ExpireAfterTailTicks,
    ForceRecycleOnCapacityPressure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentReason {
    ReusedExactPitch,
    ReusedReleasingVoice,
    AllocatedIdleVoice,
    StolenReleasingVoice,
    StolenActiveVoice,
    BatchOptimalPairing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyGlideConfig {
    pub voice_capacity: usize,
    pub max_glide_interval_semitones: u8,
    pub glide_time_ticks: u64,
    pub release_tail_ticks: u64,
    pub pairing_mode: GlidePairingMode,
    pub steal_policy: VoiceStealPolicy,
    pub recycle_rule: ReleaseRecycleRule,
    pub allow_active_steal: bool,
    pub prefer_unreleased_on_tie: bool,
}

impl PolyGlideConfig {
    pub fn default_spec() -> Self {
        Self {
            voice_capacity: DEFAULT_VOICE_CAPACITY,
            max_glide_interval_semitones: DEFAULT_MAX_GLIDE_SEMITONES,
            glide_time_ticks: DEFAULT_GLIDE_TIME_TICKS,
            release_tail_ticks: DEFAULT_RELEASE_TAIL_TICKS,
            pairing_mode: GlidePairingMode::MinimumTotalSemitoneCost,
            steal_policy: VoiceStealPolicy::OldestReleasingThenLowestPitch,
            recycle_rule: ReleaseRecycleRule::ExpireAfterTailTicks,
            allow_active_steal: true,
            prefer_unreleased_on_tie: false,
        }
    }

    pub fn validate(&self) -> Result<(), PolyGlideAssignError> {
        if self.voice_capacity < MIN_VOICES || self.voice_capacity > MAX_VOICES {
            return Err(PolyGlideAssignError::InvalidVoiceCapacity {
                capacity: self.voice_capacity,
                min: MIN_VOICES,
                max: MAX_VOICES,
            });
        }
        if self.max_glide_interval_semitones > MAX_GLIDE_INTERVAL_SEMITONES {
            return Err(PolyGlideAssignError::InvalidGlideInterval {
                semitones: self.max_glide_interval_semitones,
                max: MAX_GLIDE_INTERVAL_SEMITONES,
            });
        }
        if self.release_tail_ticks > MAX_RELEASE_TAIL_TICKS {
            return Err(PolyGlideAssignError::InvalidReleaseTailTicks {
                ticks: self.release_tail_ticks,
                max: MAX_RELEASE_TAIL_TICKS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncomingNote {
    pub note_id: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub channel: u8,
}

impl IncomingNote {
    pub fn validate(&self) -> Result<(), PolyGlideAssignError> {
        if self.pitch > MAX_MIDI_PITCH {
            return Err(PolyGlideAssignError::InvalidMidiPitch { pitch: self.pitch });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceSlot {
    pub voice_id: usize,
    pub state: VoiceState,
    pub note_id: Option<u64>,
    pub current_pitch: Option<u8>,
    pub source_pitch: Option<u8>,
    pub target_pitch: Option<u8>,
    pub glide_semitones: u8,
    pub glide_time_ticks: u64,
    pub started_at_tick: u64,
    pub released_at_tick: Option<u64>,
    pub recycle_deadline_tick: Option<u64>,
    pub last_used_seq: u64,
}

impl VoiceSlot {
    fn new_idle(voice_id: usize) -> Self {
        Self {
            voice_id,
            state: VoiceState::Idle,
            note_id: None,
            current_pitch: None,
            source_pitch: None,
            target_pitch: None,
            glide_semitones: 0,
            glide_time_ticks: 0,
            started_at_tick: 0,
            released_at_tick: None,
            recycle_deadline_tick: None,
            last_used_seq: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlideAssignment {
    pub note_id: u64,
    pub voice_id: usize,
    pub source_pitch: u8,
    pub target_pitch: u8,
    pub semitone_distance: u8,
    pub signed_semitone_delta: i16,
    pub glide_time_ticks: u64,
    pub reason: AssignmentReason,
    pub glide_active: bool,
    pub preempted_note_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecycledVoiceRecord {
    pub voice_id: usize,
    pub previous_note_id: Option<u64>,
    pub last_pitch: Option<u8>,
    pub released_at_tick: u64,
    pub recycled_at_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchPairingSummary {
    pub assignments: Vec<GlideAssignment>,
    pub total_semitone_cost: u32,
    pub exact_pitch_matches: usize,
    pub glide_transitions: usize,
    pub max_glide_span: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignerStats {
    pub active_voices: usize,
    pub releasing_voices: usize,
    pub idle_voices: usize,
    pub total_recycled: u64,
    pub total_stolen: u64,
    pub total_glides: u64,
}

pub fn semitone_distance(a: u8, b: u8) -> u8 {
    a.abs_diff(b)
}

pub fn signed_semitone_delta(from_pitch: u8, to_pitch: u8) -> i16 {
    i16::from(to_pitch) - i16::from(from_pitch)
}

pub fn is_glide_within_limit(from_pitch: u8, to_pitch: u8, max_semitones: u8) -> bool {
    semitone_distance(from_pitch, to_pitch) <= max_semitones
}

fn validate_pitch_slice(pitches: &[u8]) -> Result<(), PolyGlideAssignError> {
    if pitches.len() > MAX_CHORD_NOTES {
        return Err(PolyGlideAssignError::TooManyNotes {
            count: pitches.len(),
            max: MAX_CHORD_NOTES,
        });
    }
    for &pitch in pitches {
        if pitch > MAX_MIDI_PITCH {
            return Err(PolyGlideAssignError::InvalidMidiPitch { pitch });
        }
    }
    Ok(())
}

fn optimal_sorted_pairing(
    sorted_a: &[(u8, usize)],
    sorted_b: &[(u8, usize)],
) -> Vec<(usize, usize, u8)> {
    let m = sorted_a.len();
    let n = sorted_b.len();
    if m == 0 || n == 0 {
        return Vec::new();
    }
    let inf = u64::MAX / 4;
    let mut dp = vec![vec![inf; n + 1]; m + 1];
    let mut take = vec![vec![false; n + 1]; m + 1];
    for col in 0..=n {
        dp[0][col] = 0;
    }
    for i in 1..=m {
        for j in i..=n {
            let skip = dp[i][j - 1];
            let pair_cost = dp[i - 1][j - 1].saturating_add(u64::from(semitone_distance(
                sorted_a[i - 1].0,
                sorted_b[j - 1].0,
            )));
            if pair_cost <= skip {
                dp[i][j] = pair_cost;
                take[i][j] = true;
            } else {
                dp[i][j] = skip;
            }
        }
    }
    let mut pairs = Vec::with_capacity(m);
    let mut i = m;
    let mut j = n;
    while i > 0 {
        if take[i][j] {
            let (pa, idx_a) = sorted_a[i - 1];
            let (pb, idx_b) = sorted_b[j - 1];
            pairs.push((idx_a, idx_b, semitone_distance(pa, pb)));
            i -= 1;
            j -= 1;
        } else {
            j -= 1;
        }
    }
    pairs.reverse();
    pairs
}

fn greedy_nearest_pairing(
    source_pitches: &[u8],
    target_pitches: &[u8],
    exact_first: bool,
) -> Vec<(usize, usize, u8)> {
    let mut used_sources = BTreeSet::new();
    let mut used_targets = BTreeSet::new();
    let mut result = Vec::new();

    if exact_first {
        for (ti, &tp) in target_pitches.iter().enumerate() {
            if let Some((si, _)) = source_pitches
                .iter()
                .enumerate()
                .find(|&(si, &sp)| !used_sources.contains(&si) && sp == tp)
            {
                used_sources.insert(si);
                used_targets.insert(ti);
                result.push((si, ti, 0));
            }
        }
    }

    for (ti, &tp) in target_pitches.iter().enumerate() {
        if used_targets.contains(&ti) {
            continue;
        }
        let mut best: Option<(u8, u8, usize)> = None;
        for (si, &sp) in source_pitches.iter().enumerate() {
            if used_sources.contains(&si) {
                continue;
            }
            let dist = semitone_distance(sp, tp);
            let candidate = (dist, sp, si);
            if best.is_none_or(|b| candidate < b) {
                best = Some(candidate);
            }
        }
        if let Some((dist, _, si)) = best {
            used_sources.insert(si);
            used_targets.insert(ti);
            result.push((si, ti, dist));
        }
    }

    result.sort_by_key(|&(si, ti, _)| (ti, si));
    result
}

pub fn poly_glide_voice_pitch_assign(
    source_pitches: &[u8],
    target_pitches: &[u8],
    max_glide_semitones: u8,
    mode: GlidePairingMode,
) -> Result<Vec<(usize, usize, u8)>, PolyGlideAssignError> {
    validate_pitch_slice(source_pitches)?;
    validate_pitch_slice(target_pitches)?;
    if max_glide_semitones > MAX_GLIDE_INTERVAL_SEMITONES {
        return Err(PolyGlideAssignError::InvalidGlideInterval {
            semitones: max_glide_semitones,
            max: MAX_GLIDE_INTERVAL_SEMITONES,
        });
    }
    if source_pitches.is_empty() || target_pitches.is_empty() {
        return Ok(Vec::new());
    }

    let pairs = match mode {
        GlidePairingMode::MinimumTotalSemitoneCost => {
            let mut sorted_src: Vec<(u8, usize)> = source_pitches
                .iter()
                .copied()
                .enumerate()
                .map(|(i, p)| (p, i))
                .collect();
            let mut sorted_tgt: Vec<(u8, usize)> = target_pitches
                .iter()
                .copied()
                .enumerate()
                .map(|(i, p)| (p, i))
                .collect();
            sorted_src.sort();
            sorted_tgt.sort();
            if sorted_src.len() <= sorted_tgt.len() {
                optimal_sorted_pairing(&sorted_src, &sorted_tgt)
            } else {
                optimal_sorted_pairing(&sorted_tgt, &sorted_src)
                    .into_iter()
                    .map(|(ti, si, d)| (si, ti, d))
                    .collect()
            }
        }
        GlidePairingMode::NearestPitch => {
            greedy_nearest_pairing(source_pitches, target_pitches, false)
        }
        GlidePairingMode::PreferSamePitchThenNearest => {
            greedy_nearest_pairing(source_pitches, target_pitches, true)
        }
    };

    let mut ordered = pairs;
    ordered.sort_by_key(|&(si, ti, _)| (ti, si));
    Ok(ordered)
}

pub struct PolyGlideVoiceAssigner {
    config: PolyGlideConfig,
    voices: Vec<VoiceSlot>,
    active_note_to_voice: BTreeMap<u64, usize>,
    releasing_voices: BTreeSet<(u64, usize)>,
    current_tick: u64,
    seq_counter: u64,
    total_recycled: u64,
    total_stolen: u64,
    total_glides: u64,
}

impl PolyGlideVoiceAssigner {
    pub fn new(config: PolyGlideConfig) -> Result<Self, PolyGlideAssignError> {
        config.validate()?;
        let mut voices = Vec::with_capacity(config.voice_capacity);
        for voice_id in 0..config.voice_capacity {
            voices.push(VoiceSlot::new_idle(voice_id));
        }
        Ok(Self {
            config,
            voices,
            active_note_to_voice: BTreeMap::new(),
            releasing_voices: BTreeSet::new(),
            current_tick: 0,
            seq_counter: 0,
            total_recycled: 0,
            total_stolen: 0,
            total_glides: 0,
        })
    }

    pub fn config(&self) -> &PolyGlideConfig {
        &self.config
    }

    pub fn voices(&self) -> &[VoiceSlot] {
        &self.voices
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn active_count(&self) -> usize {
        self.active_note_to_voice.len()
    }

    pub fn releasing_count(&self) -> usize {
        self.releasing_voices.len()
    }

    pub fn idle_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.state == VoiceState::Idle)
            .count()
    }

    pub fn stats(&self) -> AssignerStats {
        AssignerStats {
            active_voices: self.active_count(),
            releasing_voices: self.releasing_count(),
            idle_voices: self.idle_count(),
            total_recycled: self.total_recycled,
            total_stolen: self.total_stolen,
            total_glides: self.total_glides,
        }
    }

    pub fn find_voice_for_note(&self, note_id: u64) -> Option<&VoiceSlot> {
        let &voice_id = self.active_note_to_voice.get(&note_id)?;
        self.voices.get(voice_id)
    }

    pub fn snapshot_pitch_map(&self) -> BTreeMap<usize, u8> {
        let mut map = BTreeMap::new();
        for voice in &self.voices {
            if voice.state != VoiceState::Idle
                && let Some(pitch) = voice.current_pitch
            {
                map.insert(voice.voice_id, pitch);
            }
        }
        map
    }

    fn check_and_update_tick(&mut self, tick: u64) -> Result<(), PolyGlideAssignError> {
        if tick < self.current_tick {
            return Err(PolyGlideAssignError::InvalidTickOrder {
                current_tick: tick,
                previous_tick: self.current_tick,
            });
        }
        self.current_tick = tick;
        Ok(())
    }

    pub fn advance_tick(
        &mut self,
        tick: u64,
    ) -> Result<Vec<RecycledVoiceRecord>, PolyGlideAssignError> {
        self.recycle_expired_voices(tick)
    }

    pub fn recycle_expired_voices(
        &mut self,
        tick: u64,
    ) -> Result<Vec<RecycledVoiceRecord>, PolyGlideAssignError> {
        self.check_and_update_tick(tick)?;
        let expired: Vec<(u64, usize)> = self
            .releasing_voices
            .iter()
            .copied()
            .take_while(|&(deadline, _)| deadline <= tick)
            .collect();

        let mut records = Vec::with_capacity(expired.len());
        for (deadline, voice_id) in expired {
            self.releasing_voices.remove(&(deadline, voice_id));
            if let Some(voice) = self.voices.get_mut(voice_id) {
                let record = RecycledVoiceRecord {
                    voice_id,
                    previous_note_id: voice.note_id,
                    last_pitch: voice.current_pitch,
                    released_at_tick: voice.released_at_tick.unwrap_or(tick),
                    recycled_at_tick: tick,
                };
                *voice = VoiceSlot::new_idle(voice_id);
                self.total_recycled = self.total_recycled.saturating_add(1);
                records.push(record);
            }
        }
        Ok(records)
    }

    pub fn force_recycle_all_releasing(
        &mut self,
        tick: u64,
    ) -> Result<Vec<RecycledVoiceRecord>, PolyGlideAssignError> {
        self.check_and_update_tick(tick)?;
        let all: Vec<(u64, usize)> = self.releasing_voices.iter().copied().collect();
        self.releasing_voices.clear();

        let mut records = Vec::with_capacity(all.len());
        for (_, voice_id) in all {
            if let Some(voice) = self.voices.get_mut(voice_id) {
                let record = RecycledVoiceRecord {
                    voice_id,
                    previous_note_id: voice.note_id,
                    last_pitch: voice.current_pitch,
                    released_at_tick: voice.released_at_tick.unwrap_or(tick),
                    recycled_at_tick: tick,
                };
                *voice = VoiceSlot::new_idle(voice_id);
                self.total_recycled = self.total_recycled.saturating_add(1);
                records.push(record);
            }
        }
        Ok(records)
    }

    fn remove_from_releasing_set(&mut self, voice_id: usize, deadline: Option<u64>) {
        if let Some(dl) = deadline {
            self.releasing_voices.remove(&(dl, voice_id));
        }
    }

    fn select_releasing_candidate(&self, target_pitch: u8) -> Option<(usize, AssignmentReason)> {
        let exact_match = self
            .voices
            .iter()
            .filter(|v| v.state == VoiceState::Releasing && v.current_pitch == Some(target_pitch))
            .min_by_key(|v| {
                (
                    v.released_at_tick.unwrap_or(u64::MAX),
                    v.last_used_seq,
                    v.voice_id,
                )
            })
            .map(|v| (v.voice_id, AssignmentReason::ReusedExactPitch));
        if exact_match.is_some() {
            return exact_match;
        }

        match self.config.pairing_mode {
            GlidePairingMode::PreferSamePitchThenNearest
            | GlidePairingMode::NearestPitch
            | GlidePairingMode::MinimumTotalSemitoneCost => {
                let best_within = self
                    .voices
                    .iter()
                    .filter(|v| v.state == VoiceState::Releasing)
                    .filter_map(|v| {
                        let p = v.current_pitch?;
                        let d = semitone_distance(p, target_pitch);
                        Some((d, v.released_at_tick.unwrap_or(u64::MAX), v.voice_id))
                    })
                    .min();
                if let Some((dist, _, vid)) = best_within {
                    if dist <= self.config.max_glide_interval_semitones {
                        return Some((vid, AssignmentReason::ReusedReleasingVoice));
                    }
                }
            }
        }
        None
    }

    fn select_idle_voice(&self) -> Option<usize> {
        self.voices
            .iter()
            .filter(|v| v.state == VoiceState::Idle)
            .min_by_key(|v| (v.last_used_seq, v.voice_id))
            .map(|v| v.voice_id)
    }

    fn select_steal_candidate(&self, target_pitch: u8) -> Option<(usize, AssignmentReason)> {
        let releasing_steal = match self.config.steal_policy {
            VoiceStealPolicy::OldestReleasingThenLowestPitch => self
                .voices
                .iter()
                .filter(|v| v.state == VoiceState::Releasing)
                .min_by_key(|v| {
                    (
                        v.released_at_tick.unwrap_or(u64::MAX),
                        v.current_pitch.unwrap_or(u8::MAX),
                        v.voice_id,
                    )
                })
                .map(|v| v.voice_id),
            VoiceStealPolicy::LowestSemitoneDistance => self
                .voices
                .iter()
                .filter(|v| v.state == VoiceState::Releasing)
                .min_by_key(|v| {
                    let dist = v
                        .current_pitch
                        .map_or(u8::MAX, |p| semitone_distance(p, target_pitch));
                    (dist, v.released_at_tick.unwrap_or(u64::MAX), v.voice_id)
                })
                .map(|v| v.voice_id),
            VoiceStealPolicy::OldestActive => self
                .voices
                .iter()
                .filter(|v| v.state == VoiceState::Releasing)
                .min_by_key(|v| (v.started_at_tick, v.last_used_seq, v.voice_id))
                .map(|v| v.voice_id),
        };
        if let Some(vid) = releasing_steal {
            return Some((vid, AssignmentReason::StolenReleasingVoice));
        }

        if !self.config.allow_active_steal {
            return None;
        }

        let active_steal = match self.config.steal_policy {
            VoiceStealPolicy::OldestReleasingThenLowestPitch => self
                .voices
                .iter()
                .filter(|v| v.state == VoiceState::Active)
                .min_by_key(|v| {
                    (
                        v.started_at_tick,
                        v.current_pitch.unwrap_or(u8::MAX),
                        v.voice_id,
                    )
                })
                .map(|v| v.voice_id),
            VoiceStealPolicy::LowestSemitoneDistance => self
                .voices
                .iter()
                .filter(|v| v.state == VoiceState::Active)
                .min_by_key(|v| {
                    let dist = v
                        .current_pitch
                        .map_or(u8::MAX, |p| semitone_distance(p, target_pitch));
                    (dist, v.started_at_tick, v.voice_id)
                })
                .map(|v| v.voice_id),
            VoiceStealPolicy::OldestActive => self
                .voices
                .iter()
                .filter(|v| v.state == VoiceState::Active)
                .min_by_key(|v| (v.started_at_tick, v.last_used_seq, v.voice_id))
                .map(|v| v.voice_id),
        };
        active_steal.map(|vid| (vid, AssignmentReason::StolenActiveVoice))
    }

    fn commit_voice_assignment(
        &mut self,
        voice_id: usize,
        note: IncomingNote,
        reason: AssignmentReason,
    ) -> Result<GlideAssignment, PolyGlideAssignError> {
        let capacity = self.voices.len();
        if voice_id >= capacity {
            return Err(PolyGlideAssignError::VoiceIdOutOfRange { voice_id, capacity });
        }

        self.seq_counter = self.seq_counter.saturating_add(1);
        let seq = self.seq_counter;
        let max_glide = self.config.max_glide_interval_semitones;
        let configured_glide_ticks = self.config.glide_time_ticks;

        let (prev_state, prev_note_id, prev_pitch, prev_deadline) = {
            let slot = &self.voices[voice_id];
            (
                slot.state,
                slot.note_id,
                slot.current_pitch,
                slot.recycle_deadline_tick,
            )
        };

        if prev_state == VoiceState::Releasing {
            self.remove_from_releasing_set(voice_id, prev_deadline);
        }
        let preempted_note_id = if prev_state == VoiceState::Active {
            if let Some(old_note_id) = prev_note_id {
                self.active_note_to_voice.remove(&old_note_id);
            }
            self.total_stolen = self.total_stolen.saturating_add(1);
            prev_note_id
        } else if prev_state == VoiceState::Releasing
            && reason == AssignmentReason::StolenReleasingVoice
        {
            self.total_stolen = self.total_stolen.saturating_add(1);
            prev_note_id
        } else {
            None
        };

        let source_pitch = prev_pitch.unwrap_or(note.pitch);
        let distance = semitone_distance(source_pitch, note.pitch);
        let glide_active = prev_pitch.is_some()
            && distance > 0
            && distance <= max_glide
            && configured_glide_ticks > 0;
        let applied_glide_ticks = if glide_active {
            configured_glide_ticks
        } else {
            0
        };
        let delta = signed_semitone_delta(source_pitch, note.pitch);

        if glide_active {
            self.total_glides = self.total_glides.saturating_add(1);
        }

        if let Some(slot) = self.voices.get_mut(voice_id) {
            slot.state = VoiceState::Active;
            slot.note_id = Some(note.note_id);
            slot.current_pitch = Some(note.pitch);
            slot.source_pitch = Some(source_pitch);
            slot.target_pitch = Some(note.pitch);
            slot.glide_semitones = if glide_active { distance } else { 0 };
            slot.glide_time_ticks = applied_glide_ticks;
            slot.started_at_tick = note.start_tick;
            slot.released_at_tick = None;
            slot.recycle_deadline_tick = None;
            slot.last_used_seq = seq;
        }
        self.active_note_to_voice.insert(note.note_id, voice_id);

        Ok(GlideAssignment {
            note_id: note.note_id,
            voice_id,
            source_pitch,
            target_pitch: note.pitch,
            semitone_distance: distance,
            signed_semitone_delta: delta,
            glide_time_ticks: applied_glide_ticks,
            reason,
            glide_active,
            preempted_note_id,
        })
    }

    pub fn assign_note_on(
        &mut self,
        note: IncomingNote,
    ) -> Result<GlideAssignment, PolyGlideAssignError> {
        note.validate()?;
        if self.active_note_to_voice.contains_key(&note.note_id) {
            return Err(PolyGlideAssignError::DuplicateActiveNoteId {
                note_id: note.note_id,
            });
        }
        self.recycle_expired_voices(note.start_tick)?;

        if let Some((voice_id, reason)) = self.select_releasing_candidate(note.pitch) {
            return self.commit_voice_assignment(voice_id, note, reason);
        }
        if let Some(voice_id) = self.select_idle_voice() {
            return self.commit_voice_assignment(
                voice_id,
                note,
                AssignmentReason::AllocatedIdleVoice,
            );
        }
        if let Some((voice_id, reason)) = self.select_steal_candidate(note.pitch) {
            return self.commit_voice_assignment(voice_id, note, reason);
        }
        Err(PolyGlideAssignError::NoAvailableVoice {
            note_id: note.note_id,
            tick: note.start_tick,
        })
    }

    pub fn release_note(
        &mut self,
        note_id: u64,
        tick: u64,
    ) -> Result<Option<usize>, PolyGlideAssignError> {
        self.recycle_expired_voices(tick)?;
        let Some(voice_id) = self.active_note_to_voice.remove(&note_id) else {
            return Err(PolyGlideAssignError::ActiveNoteNotFound { note_id });
        };

        let tail = match self.config.recycle_rule {
            ReleaseRecycleRule::ImmediateOnZeroTail => 0,
            ReleaseRecycleRule::ExpireAfterTailTicks
            | ReleaseRecycleRule::ForceRecycleOnCapacityPressure => self.config.release_tail_ticks,
        };

        if tail == 0 {
            if let Some(slot) = self.voices.get_mut(voice_id) {
                *slot = VoiceSlot::new_idle(voice_id);
                self.total_recycled = self.total_recycled.saturating_add(1);
            }
            return Ok(Some(voice_id));
        }

        let deadline = tick.saturating_add(tail);
        if let Some(slot) = self.voices.get_mut(voice_id) {
            slot.state = VoiceState::Releasing;
            slot.released_at_tick = Some(tick);
            slot.recycle_deadline_tick = Some(deadline);
        }
        self.releasing_voices.insert((deadline, voice_id));
        Ok(Some(voice_id))
    }

    pub fn assign_chord_batch(
        &mut self,
        notes: &[IncomingNote],
    ) -> Result<BatchPairingSummary, PolyGlideAssignError> {
        if notes.len() > MAX_CHORD_NOTES {
            return Err(PolyGlideAssignError::TooManyNotes {
                count: notes.len(),
                max: MAX_CHORD_NOTES,
            });
        }
        if notes.is_empty() {
            return Ok(BatchPairingSummary {
                assignments: Vec::new(),
                total_semitone_cost: 0,
                exact_pitch_matches: 0,
                glide_transitions: 0,
                max_glide_span: 0,
            });
        }

        let mut seen_ids = BTreeSet::new();
        let mut batch_tick = self.current_tick;
        for note in notes {
            note.validate()?;
            if self.active_note_to_voice.contains_key(&note.note_id)
                || !seen_ids.insert(note.note_id)
            {
                return Err(PolyGlideAssignError::DuplicateActiveNoteId {
                    note_id: note.note_id,
                });
            }
            if note.start_tick > batch_tick {
                batch_tick = note.start_tick;
            }
        }
        self.recycle_expired_voices(batch_tick)?;

        let releasing_slots: Vec<(usize, u8)> = self
            .voices
            .iter()
            .filter(|v| v.state == VoiceState::Releasing)
            .filter_map(|v| v.current_pitch.map(|p| (v.voice_id, p)))
            .collect();
        let source_pitches: Vec<u8> = releasing_slots.iter().map(|&(_, p)| p).collect();
        let target_pitches: Vec<u8> = notes.iter().map(|n| n.pitch).collect();

        let paired = poly_glide_voice_pitch_assign(
            &source_pitches,
            &target_pitches,
            self.config.max_glide_interval_semitones,
            self.config.pairing_mode,
        )?;

        let mut target_to_voice = BTreeMap::new();
        for (src_idx, tgt_idx, dist) in paired {
            if dist <= self.config.max_glide_interval_semitones {
                if let Some(&(voice_id, _)) = releasing_slots.get(src_idx) {
                    target_to_voice.insert(tgt_idx, voice_id);
                }
            }
        }

        let mut assignments = Vec::with_capacity(notes.len());
        let mut total_semitone_cost = 0_u32;
        let mut exact_pitch_matches = 0_usize;
        let mut glide_transitions = 0_usize;
        let mut max_glide_span = 0_u8;

        for (tgt_idx, &note) in notes.iter().enumerate() {
            let assignment = if let Some(&voice_id) = target_to_voice.get(&tgt_idx) {
                self.commit_voice_assignment(voice_id, note, AssignmentReason::BatchOptimalPairing)?
            } else {
                self.assign_note_on(note)?
            };
            total_semitone_cost =
                total_semitone_cost.saturating_add(u32::from(assignment.semitone_distance));
            if assignment.semitone_distance == 0 {
                exact_pitch_matches += 1;
            }
            if assignment.glide_active {
                glide_transitions += 1;
            }
            if assignment.semitone_distance > max_glide_span {
                max_glide_span = assignment.semitone_distance;
            }
            assignments.push(assignment);
        }

        Ok(BatchPairingSummary {
            assignments,
            total_semitone_cost,
            exact_pitch_matches,
            glide_transitions,
            max_glide_span,
        })
    }
}

#[cfg(test)]
mod tests;
