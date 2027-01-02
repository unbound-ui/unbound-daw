use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 9600;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const BASIS_POINT_FULL: u32 = 10_000;
const BASIS_POINT_HALF: u32 = 5_000;
const MAX_SWING_BP: u32 = 7_500;
const MIN_SWING_BP: u32 = 5_000;
const MAX_TIME_SIG_NUM: u8 = 32;
const MIN_TIME_SIG_NUM: u8 = 1;
const MAX_NOTES_PER_BATCH: usize = 65_536;
const MAX_LAYERS_PER_VOICE: usize = 16;
const MAX_GHOSTS_PER_MEASURE: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumGrooveError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidVelocityRange {
        min_vel: u8,
        max_vel: u8,
    },
    InvalidVelocityWindow {
        start: u8,
        end: u8,
    },
    InvalidSwingRatio {
        swing_bp: u32,
    },
    InvalidDensity {
        density_bp: u32,
    },
    InvalidScalingRatio {
        ratio_bp: u32,
    },
    InvalidGapWindow {
        gap_ticks: u64,
    },
    InvalidDuration {
        duration_ticks: u64,
    },
    InvalidMeasureCount {
        count: u64,
    },
    TickOverflow {
        raw_tick: i64,
        source_ppq: u32,
    },
    BatchTooLarge {
        count: usize,
        limit: usize,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    DuplicateGroupId {
        group_id: u64,
    },
    GroupNotFound {
        group_id: u64,
    },
    GroupLocked {
        group_id: u64,
    },
    EmptyLayerMap {
        voice: DrumVoiceRole,
    },
    TooManyLayers {
        voice: DrumVoiceRole,
        count: usize,
    },
    LayerGapDetected {
        voice: DrumVoiceRole,
        missing_start: u8,
        missing_end: u8,
    },
    LayerOverlapDetected {
        voice: DrumVoiceRole,
        overlap_start: u8,
        overlap_end: u8,
    },
    InvalidCrossfade {
        zone_id: u8,
        low: u8,
        high: u8,
    },
    InvalidRoundRobinCount {
        zone_id: u8,
        count: u8,
    },
    InvalidGhostLimit {
        limit: usize,
    },
    InvalidBeatTarget {
        beat_index: u8,
        beats_per_measure: u8,
    },
    InvalidSubdivisionStep {
        step: u8,
    },
    NegativePushPullExceeded {
        offset_ticks: i64,
        max_abs: u64,
    },
    EmptyNoteSequence,
    InvalidLayerId {
        layer_id: u8,
    },
    InvalidPresetName {
        name: String,
    },
}

impl fmt::Display for DrumGrooveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "不支持的 PPQ 时间基准值：{ppq}（允许范围 {MIN_PPQ}..={MAX_PPQ}）"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "无效的拍号配置：{numerator}/{denominator}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "无效的 MIDI 力度值：{velocity}（允许范围 {MIN_VELOCITY}..={MAX_VELOCITY}）"
                )
            }
            Self::InvalidVelocityRange { min_vel, max_vel } => {
                write!(f, "无效的力度区间：{min_vel}..={max_vel}")
            }
            Self::InvalidVelocityWindow { start, end } => {
                write!(f, "无效的力度分层窗口：{start}..={end}")
            }
            Self::InvalidSwingRatio { swing_bp } => {
                write!(
                    f,
                    "摇摆比例超出范围：{swing_bp} bp（允许范围 {MIN_SWING_BP}..={MAX_SWING_BP}）"
                )
            }
            Self::InvalidDensity { density_bp } => {
                write!(
                    f,
                    "幽灵音密度超出范围：{density_bp} bp（允许范围 0..={BASIS_POINT_FULL}）"
                )
            }
            Self::InvalidScalingRatio { ratio_bp } => {
                write!(
                    f,
                    "重音缩放倍率无效：{ratio_bp} bp（必须大于 0 且不超过 40000）"
                )
            }
            Self::InvalidGapWindow { gap_ticks } => {
                write!(f, "最小防冲突间隔窗口无效：{gap_ticks} ticks")
            }
            Self::InvalidDuration { duration_ticks } => {
                write!(f, "音符时值无效：{duration_ticks} ticks（必须大于 0）")
            }
            Self::InvalidMeasureCount { count } => {
                write!(f, "小节数量无效：{count}（必须大于 0）")
            }
            Self::TickOverflow {
                raw_tick,
                source_ppq,
            } => {
                write!(
                    f,
                    "Tick 换算发生溢出：原始值 {raw_tick}，源 PPQ {source_ppq}"
                )
            }
            Self::BatchTooLarge { count, limit } => {
                write!(f, "单批音符数量超出上限：{count}（上限 {limit}）")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识：{note_id}")
            }
            Self::DuplicateGroupId { group_id } => {
                write!(f, "检测到重复的重音组标识：{group_id}")
            }
            Self::GroupNotFound { group_id } => {
                write!(f, "未找到指定的重音组：{group_id}")
            }
            Self::GroupLocked { group_id } => {
                write!(f, "重音组已锁定，禁止修改：{group_id}")
            }
            Self::EmptyLayerMap { voice } => {
                write!(f, "鼓件 {voice:?} 的力度分层映射为空")
            }
            Self::TooManyLayers { voice, count } => {
                write!(
                    f,
                    "鼓件 {voice:?} 的力度分层数量超出上限：{count}（上限 {MAX_LAYERS_PER_VOICE}）"
                )
            }
            Self::LayerGapDetected {
                voice,
                missing_start,
                missing_end,
            } => {
                write!(
                    f,
                    "鼓件 {voice:?} 的力度分层存在覆盖空洞：{missing_start}..={missing_end}"
                )
            }
            Self::LayerOverlapDetected {
                voice,
                overlap_start,
                overlap_end,
            } => {
                write!(
                    f,
                    "鼓件 {voice:?} 的力度分层存在非法重叠：{overlap_start}..={overlap_end}"
                )
            }
            Self::InvalidCrossfade { zone_id, low, high } => {
                write!(
                    f,
                    "分层 {zone_id} 的交叉淡化区间无效：下限 {low}，上限 {high}"
                )
            }
            Self::InvalidRoundRobinCount { zone_id, count } => {
                write!(
                    f,
                    "分层 {zone_id} 的轮询采样数无效：{count}（必须至少为 1）"
                )
            }
            Self::InvalidGhostLimit { limit } => {
                write!(
                    f,
                    "每小节幽灵音数量上限无效：{limit}（上限 {MAX_GHOSTS_PER_MEASURE}）"
                )
            }
            Self::InvalidBeatTarget {
                beat_index,
                beats_per_measure,
            } => {
                write!(
                    f,
                    "目标拍索引越界：{beat_index}（每小节共 {beats_per_measure} 拍）"
                )
            }
            Self::InvalidSubdivisionStep { step } => {
                write!(f, "无效的十六分细分步索引：{step}（必须为 0..=3）")
            }
            Self::NegativePushPullExceeded {
                offset_ticks,
                max_abs,
            } => {
                write!(
                    f,
                    "幽灵音微时差偏移超出允许上限：{offset_ticks}（最大绝对值 {max_abs}）"
                )
            }
            Self::EmptyNoteSequence => {
                write!(f, "输入音符序列为空，无法执行当前操作")
            }
            Self::InvalidLayerId { layer_id } => {
                write!(f, "无效的力度分层编号：{layer_id}")
            }
            Self::InvalidPresetName { name } => {
                write!(f, "未识别的预设名称：{name}")
            }
        }
    }
}

impl Error for DrumGrooveError {}

pub fn authoritative_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, DrumGrooveError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&source_ppq) {
        return Err(DrumGrooveError::InvalidPpq { ppq: source_ppq });
    }
    if source_ppq as u64 == DEFAULT_PPQ {
        return Ok(raw_tick);
    }
    let numerator = i128::from(raw_tick) * i128::from(DEFAULT_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| DrumGrooveError::TickOverflow {
        raw_tick,
        source_ppq,
    })
}

pub fn denormalize_tick(tick_960: i64, target_ppq: u32) -> Result<i64, DrumGrooveError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&target_ppq) {
        return Err(DrumGrooveError::InvalidPpq { ppq: target_ppq });
    }
    if target_ppq as u64 == DEFAULT_PPQ {
        return Ok(tick_960);
    }
    let numerator = i128::from(tick_960) * i128::from(target_ppq);
    let denom = i128::from(DEFAULT_PPQ);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| DrumGrooveError::TickOverflow {
        raw_tick: tick_960,
        source_ppq: target_ppq,
    })
}

fn clamp_velocity(value: i64) -> u8 {
    if value < i64::from(MIN_VELOCITY) {
        MIN_VELOCITY
    } else if value > i64::from(MAX_VELOCITY) {
        MAX_VELOCITY
    } else {
        value as u8
    }
}

fn clamp_velocity_with_bounds(value: i64, floor_vel: u8, ceiling_vel: u8) -> (u8, bool, bool) {
    let lo = i64::from(floor_vel.max(MIN_VELOCITY));
    let hi = i64::from(ceiling_vel.min(MAX_VELOCITY));
    if value < lo {
        (lo as u8, true, false)
    } else if value > hi {
        (hi as u8, false, true)
    } else {
        (value as u8, false, false)
    }
}

fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn deterministic_hash(seed: u64, note_id: u64, measure_idx: u64, step_idx: u64, tag: u64) -> u64 {
    let mut state = seed
        ^ note_id.wrapping_mul(0x517c_c1b7_2722_0a95)
        ^ measure_idx.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ step_idx.wrapping_mul(0xd6e8_feb8_6659_fd93)
        ^ tag.wrapping_mul(0xa24b_aed4_963e_e407);
    splitmix64_next(&mut state)
}

fn hash_to_bp(hash_value: u64) -> u32 {
    (hash_value % u64::from(BASIS_POINT_FULL)) as u32
}

fn hash_to_signed_range(hash_value: u64, max_abs: u64) -> i64 {
    if max_abs == 0 {
        return 0;
    }
    let span = max_abs.saturating_mul(2).saturating_add(1);
    let raw = hash_value % span;
    (raw as i64) - (max_abs as i64)
}

fn fnv1a_update_u64(acc: &mut u64, value: u64) {
    let bytes = value.to_le_bytes();
    for b in bytes {
        *acc ^= u64::from(b);
        *acc = acc.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u8(acc: &mut u64, value: u8) {
    *acc ^= u64::from(value);
    *acc = acc.wrapping_mul(FNV_PRIME);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignatureSpec {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignatureSpec {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, DrumGrooveError> {
        let valid_denom = matches!(denominator, 2 | 4 | 8 | 16);
        if !(MIN_TIME_SIG_NUM..=MAX_TIME_SIG_NUM).contains(&numerator) || !valid_denom {
            return Err(DrumGrooveError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn three_four() -> Self {
        Self {
            numerator: 3,
            denominator: 4,
        }
    }

    pub fn six_eight() -> Self {
        Self {
            numerator: 6,
            denominator: 8,
        }
    }

    pub fn beat_ticks(self) -> u64 {
        (DEFAULT_PPQ * 4) / u64::from(self.denominator)
    }

    pub fn measure_ticks(self) -> u64 {
        self.beat_ticks() * u64::from(self.numerator)
    }

    pub fn sixteenth_ticks(self) -> u64 {
        DEFAULT_PPQ / 4
    }

    pub fn total_sixteenths_per_measure(self) -> u64 {
        self.measure_ticks() / self.sixteenth_ticks()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumVoiceRole {
    Kick,
    Snare,
    SnareRimshot,
    SnareCrossStick,
    HiHatClosed,
    HiHatOpen,
    HiHatPedal,
    TomHigh,
    TomMid,
    TomLow,
    Crash,
    Ride,
    RideBell,
    Clap,
    Percussion,
    Other,
}

impl DrumVoiceRole {
    pub fn from_gm_midi_note(midi_note: u8) -> Self {
        match midi_note {
            35 | 36 => Self::Kick,
            37 => Self::SnareCrossStick,
            38 => Self::Snare,
            39 => Self::Clap,
            40 => Self::SnareRimshot,
            41 | 43 => Self::TomLow,
            42 => Self::HiHatClosed,
            44 => Self::HiHatPedal,
            45 | 47 => Self::TomMid,
            46 => Self::HiHatOpen,
            48 | 50 => Self::TomHigh,
            49 | 52 | 55 | 57 => Self::Crash,
            51 | 59 => Self::Ride,
            53 => Self::RideBell,
            54 | 56 | 58 | 60..=81 => Self::Percussion,
            _ => Self::Other,
        }
    }

    pub fn default_gm_note(self) -> u8 {
        match self {
            Self::Kick => 36,
            Self::Snare => 38,
            Self::SnareRimshot => 40,
            Self::SnareCrossStick => 37,
            Self::HiHatClosed => 42,
            Self::HiHatOpen => 46,
            Self::HiHatPedal => 44,
            Self::TomHigh => 48,
            Self::TomMid => 45,
            Self::TomLow => 41,
            Self::Crash => 49,
            Self::Ride => 51,
            Self::RideBell => 53,
            Self::Clap => 39,
            Self::Percussion => 56,
            Self::Other => 60,
        }
    }

    pub fn is_snare_family(self) -> bool {
        matches!(
            self,
            Self::Snare | Self::SnareRimshot | Self::SnareCrossStick
        )
    }

    pub fn is_hihat_family(self) -> bool {
        matches!(self, Self::HiHatClosed | Self::HiHatOpen | Self::HiHatPedal)
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::SnareRimshot => "军鼓边击",
            Self::SnareCrossStick => "军鼓搭棒",
            Self::HiHatClosed => "闭镲",
            Self::HiHatOpen => "开镲",
            Self::HiHatPedal => "踩镲踏板",
            Self::TomHigh => "高音通鼓",
            Self::TomMid => "中音通鼓",
            Self::TomLow => "低音通鼓",
            Self::Crash => "碎音镲",
            Self::Ride => "叮叮镲",
            Self::RideBell => "镲帽",
            Self::Clap => "拍手",
            Self::Percussion => "打击乐",
            Self::Other => "其他鼓件",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccentGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VelocityLayerId(pub u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteSourceTag {
    Original,
    AutoGhost,
    AccentScaled,
    CollisionShifted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumNoteEvent {
    pub note_id: u64,
    pub track_id: u32,
    pub midi_note: u8,
    pub voice_role: DrumVoiceRole,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub channel: u8,
    pub is_ghost: bool,
    pub accent_group_id: Option<AccentGroupId>,
    pub source_tag: NoteSourceTag,
}

impl DrumNoteEvent {
    pub fn new(
        note_id: u64,
        track_id: u32,
        midi_note: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
    ) -> Result<Self, DrumGrooveError> {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&velocity) {
            return Err(DrumGrooveError::InvalidVelocity { velocity });
        }
        if duration_ticks == 0 {
            return Err(DrumGrooveError::InvalidDuration { duration_ticks });
        }
        Ok(Self {
            note_id,
            track_id,
            midi_note,
            voice_role: DrumVoiceRole::from_gm_midi_note(midi_note),
            start_tick,
            duration_ticks,
            velocity,
            channel: 9,
            is_ghost: false,
            accent_group_id: None,
            source_tag: NoteSourceTag::Original,
        })
    }

    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn with_accent_group(mut self, group_id: AccentGroupId) -> Self {
        self.accent_group_id = Some(group_id);
        self
    }

    pub fn with_voice_role(mut self, role: DrumVoiceRole) -> Self {
        self.voice_role = role;
        self
    }

    pub fn with_channel(mut self, channel: u8) -> Self {
        self.channel = channel & 0x0f;
        self
    }
}

pub fn sort_notes_canonical(notes: &mut [DrumNoteEvent]) {
    notes.sort_by_key(|n| (n.start_tick, n.voice_role, n.midi_note, n.note_id));
}

pub fn validate_note_sequence(notes: &[DrumNoteEvent]) -> Result<(), DrumGrooveError> {
    if notes.len() > MAX_NOTES_PER_BATCH {
        return Err(DrumGrooveError::BatchTooLarge {
            count: notes.len(),
            limit: MAX_NOTES_PER_BATCH,
        });
    }
    let mut seen = BTreeSet::new();
    for note in notes {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&note.velocity) {
            return Err(DrumGrooveError::InvalidVelocity {
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(DrumGrooveError::InvalidDuration {
                duration_ticks: note.duration_ticks,
            });
        }
        if !seen.insert(note.note_id) {
            return Err(DrumGrooveError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

pub fn compute_sequence_digest(notes: &[DrumNoteEvent]) -> u64 {
    let mut sorted: Vec<&DrumNoteEvent> = notes.iter().collect();
    sorted.sort_by_key(|n| (n.start_tick, n.midi_note, n.note_id));
    let mut acc = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut acc, sorted.len() as u64);
    for note in sorted {
        fnv1a_update_u64(&mut acc, note.note_id);
        fnv1a_update_u64(&mut acc, u64::from(note.track_id));
        fnv1a_update_u8(&mut acc, note.midi_note);
        fnv1a_update_u64(&mut acc, note.start_tick);
        fnv1a_update_u64(&mut acc, note.duration_ticks);
        fnv1a_update_u8(&mut acc, note.velocity);
        fnv1a_update_u8(&mut acc, u8::from(note.is_ghost));
        let gid = match note.accent_group_id {
            Some(id) => id.0,
            None => u64::MAX,
        };
        fnv1a_update_u64(&mut acc, gid);
    }
    acc
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BeatPosition {
    pub measure_index: u64,
    pub beat_index: u8,
    pub sixteenth_step: u8,
    pub tick_in_sixteenth: i64,
}

pub fn classify_beat_position(tick: u64, sig: TimeSignatureSpec) -> BeatPosition {
    let measure_ticks = sig.measure_ticks();
    let beat_ticks = sig.beat_ticks();
    let sixteenth_ticks = sig.sixteenth_ticks();
    let measure_index = tick / measure_ticks;
    let in_measure = tick % measure_ticks;
    let beat_index = (in_measure / beat_ticks) as u8;
    let in_beat = in_measure % beat_ticks;
    let raw_step = in_beat / sixteenth_ticks;
    let rem = in_beat % sixteenth_ticks;
    let (sixteenth_step, tick_in_sixteenth) = if rem > sixteenth_ticks / 2 {
        let next_step = raw_step + 1;
        let delta = -((sixteenth_ticks - rem) as i64);
        if next_step * sixteenth_ticks >= beat_ticks {
            (raw_step as u8, rem as i64)
        } else {
            (next_step as u8, delta)
        }
    } else {
        (raw_step as u8, rem as i64)
    };
    BeatPosition {
        measure_index,
        beat_index,
        sixteenth_step,
        tick_in_sixteenth,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackbeatRuleConfig {
    pub time_signature: TimeSignatureSpec,
    pub target_beats: Vec<u8>,
    pub tolerance_ticks: u64,
    pub min_primary_velocity: u8,
    pub include_rimshot: bool,
    pub include_cross_stick: bool,
    pub include_clap: bool,
}

impl BackbeatRuleConfig {
    pub fn default_for(sig: TimeSignatureSpec) -> Self {
        let target_beats = match (sig.numerator, sig.denominator) {
            (4, 4) => vec![1, 3],
            (3, 4) => vec![2],
            (6, 8) => vec![3],
            (2, 4) => vec![1],
            (5, 4) => vec![2, 4],
            (7, 8) => vec![3, 5],
            _ => {
                let mut beats = Vec::new();
                let mut idx = 1u8;
                while idx < sig.numerator {
                    beats.push(idx);
                    idx = idx.saturating_add(2);
                }
                if beats.is_empty() {
                    beats.push(0);
                }
                beats
            }
        };
        Self {
            time_signature: sig,
            target_beats,
            tolerance_ticks: 96,
            min_primary_velocity: 72,
            include_rimshot: true,
            include_cross_stick: false,
            include_clap: false,
        }
    }

    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.min_primary_velocity) {
            return Err(DrumGrooveError::InvalidVelocity {
                velocity: self.min_primary_velocity,
            });
        }
        for &beat in &self.target_beats {
            if beat >= self.time_signature.numerator {
                return Err(DrumGrooveError::InvalidBeatTarget {
                    beat_index: beat,
                    beats_per_measure: self.time_signature.numerator,
                });
            }
        }
        Ok(())
    }

    fn voice_eligible(&self, role: DrumVoiceRole) -> bool {
        match role {
            DrumVoiceRole::Snare => true,
            DrumVoiceRole::SnareRimshot => self.include_rimshot,
            DrumVoiceRole::SnareCrossStick => self.include_cross_stick,
            DrumVoiceRole::Clap => self.include_clap,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedBackbeatHit {
    pub note_id: u64,
    pub measure_index: u64,
    pub beat_index: u8,
    pub nominal_tick: u64,
    pub actual_tick: u64,
    pub timing_delta_ticks: i64,
    pub velocity: u8,
    pub voice_role: DrumVoiceRole,
    pub confidence_bp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackbeatMeasureStats {
    pub measure_index: u64,
    pub target_hits: usize,
    pub detected_hits: usize,
    pub offbeat_snare_hits: usize,
    pub average_velocity: u8,
    pub max_abs_delta_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackbeatDetectionResult {
    pub primary_hits: Vec<DetectedBackbeatHit>,
    pub primary_note_ids: BTreeSet<u64>,
    pub offbeat_snare_ids: BTreeSet<u64>,
    pub measure_stats: BTreeMap<u64, BackbeatMeasureStats>,
    pub overall_confidence_bp: u32,
    pub total_measures_scanned: u64,
}

pub fn detect_backbeat_primary_hits(
    notes: &[DrumNoteEvent],
    config: &BackbeatRuleConfig,
) -> Result<BackbeatDetectionResult, DrumGrooveError> {
    validate_note_sequence(notes)?;
    config.validate()?;
    let sig = config.time_signature;
    let measure_ticks = sig.measure_ticks();
    let beat_ticks = sig.beat_ticks();
    let target_set: BTreeSet<u8> = config.target_beats.iter().copied().collect();

    let mut primary_hits = Vec::new();
    let mut primary_note_ids = BTreeSet::new();
    let mut offbeat_snare_ids = BTreeSet::new();
    let mut per_measure_best: BTreeMap<(u64, u8), DetectedBackbeatHit> = BTreeMap::new();
    let mut offbeat_counts: BTreeMap<u64, usize> = BTreeMap::new();
    let mut max_measure = 0u64;
    let mut saw_any = false;

    for note in notes {
        if note.is_ghost {
            continue;
        }
        let m_idx = note.start_tick / measure_ticks;
        if !saw_any || m_idx > max_measure {
            max_measure = m_idx;
            saw_any = true;
        }
        if !config.voice_eligible(note.voice_role) {
            continue;
        }
        let mut matched_beat: Option<(u64, u8, u64, i64)> = None;
        let search_start = m_idx.saturating_sub(1);
        let search_end = m_idx.saturating_add(1);
        for candidate_m in search_start..=search_end {
            for &beat in &target_set {
                let nominal = candidate_m
                    .saturating_mul(measure_ticks)
                    .saturating_add(u64::from(beat).saturating_mul(beat_ticks));
                let delta = (note.start_tick as i128) - (nominal as i128);
                let abs_delta = delta.unsigned_abs() as u64;
                if abs_delta <= config.tolerance_ticks {
                    let replace = match matched_beat {
                        None => true,
                        Some((_, _, _, prev_d)) => abs_delta < prev_d.unsigned_abs() as u64,
                    };
                    if replace {
                        matched_beat = Some((candidate_m, beat, nominal, delta as i64));
                    }
                }
            }
        }
        if let Some((hit_m, hit_b, nominal, delta)) = matched_beat {
            if note.velocity >= config.min_primary_velocity {
                let abs_delta = delta.unsigned_abs();
                let timing_score = if config.tolerance_ticks == 0 {
                    BASIS_POINT_FULL
                } else {
                    let penalty = (abs_delta.saturating_mul(u64::from(BASIS_POINT_HALF)))
                        / config.tolerance_ticks.max(1);
                    BASIS_POINT_FULL.saturating_sub(penalty as u32)
                };
                let vel_span =
                    u32::from(MAX_VELOCITY.saturating_sub(config.min_primary_velocity)).max(1);
                let vel_bonus =
                    (u32::from(note.velocity.saturating_sub(config.min_primary_velocity))
                        * BASIS_POINT_FULL)
                        / vel_span;
                let confidence_bp = ((u64::from(timing_score) * 7 + u64::from(vel_bonus) * 3) / 10)
                    .min(u64::from(BASIS_POINT_FULL)) as u32;
                let candidate = DetectedBackbeatHit {
                    note_id: note.note_id,
                    measure_index: hit_m,
                    beat_index: hit_b,
                    nominal_tick: nominal,
                    actual_tick: note.start_tick,
                    timing_delta_ticks: delta,
                    velocity: note.velocity,
                    voice_role: note.voice_role,
                    confidence_bp,
                };
                let key = (hit_m, hit_b);
                let keep = match per_measure_best.get(&key) {
                    None => true,
                    Some(prev) => {
                        candidate.velocity > prev.velocity
                            || (candidate.velocity == prev.velocity
                                && candidate.timing_delta_ticks.unsigned_abs()
                                    < prev.timing_delta_ticks.unsigned_abs())
                    }
                };
                if keep {
                    per_measure_best.insert(key, candidate);
                }
            } else {
                offbeat_snare_ids.insert(note.note_id);
                *offbeat_counts.entry(m_idx).or_insert(0) += 1;
            }
        } else {
            offbeat_snare_ids.insert(note.note_id);
            *offbeat_counts.entry(m_idx).or_insert(0) += 1;
        }
    }

    let mut vel_sums: BTreeMap<u64, u64> = BTreeMap::new();
    let mut hit_counts: BTreeMap<u64, usize> = BTreeMap::new();
    let mut max_deltas: BTreeMap<u64, u64> = BTreeMap::new();
    let mut conf_sum = 0u64;

    for hit in per_measure_best.into_values() {
        primary_note_ids.insert(hit.note_id);
        conf_sum = conf_sum.saturating_add(u64::from(hit.confidence_bp));
        *vel_sums.entry(hit.measure_index).or_insert(0) += u64::from(hit.velocity);
        *hit_counts.entry(hit.measure_index).or_insert(0) += 1;
        let entry = max_deltas.entry(hit.measure_index).or_insert(0);
        let abs_d = hit.timing_delta_ticks.unsigned_abs();
        if abs_d > *entry {
            *entry = abs_d;
        }
        primary_hits.push(hit);
    }

    let total_measures = if saw_any { max_measure + 1 } else { 0 };
    let mut measure_stats = BTreeMap::new();
    for m in 0..total_measures {
        let detected = match hit_counts.get(&m) {
            Some(&c) => c,
            None => 0,
        };
        let v_sum = match vel_sums.get(&m) {
            Some(&s) => s,
            None => 0,
        };
        let avg_vel = if detected > 0 {
            (v_sum / (detected as u64)) as u8
        } else {
            0
        };
        let max_abs_delta = match max_deltas.get(&m) {
            Some(&d) => d,
            None => 0,
        };
        let offbeat_cnt = match offbeat_counts.get(&m) {
            Some(&c) => c,
            None => 0,
        };
        measure_stats.insert(
            m,
            BackbeatMeasureStats {
                measure_index: m,
                target_hits: target_set.len(),
                detected_hits: detected,
                offbeat_snare_hits: offbeat_cnt,
                average_velocity: avg_vel,
                max_abs_delta_ticks: max_abs_delta,
            },
        );
    }

    let overall_confidence_bp = if primary_hits.is_empty() {
        0
    } else {
        (conf_sum / (primary_hits.len() as u64)) as u32
    };

    Ok(BackbeatDetectionResult {
        primary_hits,
        primary_note_ids,
        offbeat_snare_ids,
        measure_stats,
        overall_confidence_bp,
        total_measures_scanned: total_measures,
    })
}

pub fn analyze_measure_backbeat_density(
    result: &BackbeatDetectionResult,
    measure_index: u64,
) -> u32 {
    match result.measure_stats.get(&measure_index) {
        None => 0,
        Some(stats) => {
            if stats.target_hits == 0 {
                0
            } else {
                let ratio = ((stats.detected_hits as u64) * u64::from(BASIS_POINT_FULL))
                    / (stats.target_hits as u64);
                ratio.min(u64::from(BASIS_POINT_FULL)) as u32
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GhostStylePreset {
    TightPocket,
    FunkShuffle,
    JazzBrush,
    NeoSoulLaidBack,
    GospelChop,
    RockLinear,
    BreakbeatGhost,
    Custom,
}

impl GhostStylePreset {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::TightPocket => "紧凑口袋",
            Self::FunkShuffle => "放克摇摆",
            Self::JazzBrush => "爵士扫鼓",
            Self::NeoSoulLaidBack => "新灵魂松弛后拍",
            Self::GospelChop => "福音切分",
            Self::RockLinear => "摇滚线性",
            Self::BreakbeatGhost => "碎拍幽灵音",
            Self::Custom => "自定义",
        }
    }

    pub fn from_slug(slug: &str) -> Result<Self, DrumGrooveError> {
        match slug {
            "tight_pocket" => Ok(Self::TightPocket),
            "funk_shuffle" => Ok(Self::FunkShuffle),
            "jazz_brush" => Ok(Self::JazzBrush),
            "neo_soul_laid_back" => Ok(Self::NeoSoulLaidBack),
            "gospel_chop" => Ok(Self::GospelChop),
            "rock_linear" => Ok(Self::RockLinear),
            "breakbeat_ghost" => Ok(Self::BreakbeatGhost),
            "custom" => Ok(Self::Custom),
            _ => Err(DrumGrooveError::InvalidPresetName {
                name: slug.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GhostVelocityProfile {
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub primary_ratio_bp: u32,
    pub velocity_jitter: u8,
    pub accent_last_before_backbeat_bonus: i16,
}

impl GhostVelocityProfile {
    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.min_velocity)
            || !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.max_velocity)
            || self.min_velocity > self.max_velocity
        {
            return Err(DrumGrooveError::InvalidVelocityRange {
                min_vel: self.min_velocity,
                max_vel: self.max_velocity,
            });
        }
        if self.primary_ratio_bp == 0 || self.primary_ratio_bp > BASIS_POINT_FULL {
            return Err(DrumGrooveError::InvalidDensity {
                density_bp: self.primary_ratio_bp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GhostTimingProfile {
    pub push_pull_ticks: i64,
    pub max_abs_push_pull: u64,
    pub humanize_max_ticks: u64,
    pub swing_ratio_bp: u32,
    pub duration_ticks: u64,
}

impl GhostTimingProfile {
    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        if self.push_pull_ticks.unsigned_abs() > self.max_abs_push_pull {
            return Err(DrumGrooveError::NegativePushPullExceeded {
                offset_ticks: self.push_pull_ticks,
                max_abs: self.max_abs_push_pull,
            });
        }
        if !(MIN_SWING_BP..=MAX_SWING_BP).contains(&self.swing_ratio_bp) {
            return Err(DrumGrooveError::InvalidSwingRatio {
                swing_bp: self.swing_ratio_bp,
            });
        }
        if self.duration_ticks == 0 {
            return Err(DrumGrooveError::InvalidDuration {
                duration_ticks: self.duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostSlotRule {
    pub beat_offset_from_measure: u8,
    pub sixteenth_step: u8,
    pub probability_bp: u32,
    pub velocity_bias: i16,
    pub extra_push_pull_ticks: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostGenerationConfig {
    pub preset: GhostStylePreset,
    pub time_signature: TimeSignatureSpec,
    pub velocity_profile: GhostVelocityProfile,
    pub timing_profile: GhostTimingProfile,
    pub density_bp: u32,
    pub max_ghosts_per_measure: usize,
    pub anchor_to_backbeat: bool,
    pub slot_rules: Vec<GhostSlotRule>,
    pub seed: u64,
    pub next_note_id: u64,
    pub track_id: u32,
    pub snare_midi_note: u8,
}

impl GhostGenerationConfig {
    pub fn from_preset(preset: GhostStylePreset, sig: TimeSignatureSpec, seed: u64) -> Self {
        let (vel_prof, timing_prof, density_bp, max_per_m, slots) = match preset {
            GhostStylePreset::TightPocket => (
                GhostVelocityProfile {
                    min_velocity: 18,
                    max_velocity: 42,
                    primary_ratio_bp: 3_000,
                    velocity_jitter: 5,
                    accent_last_before_backbeat_bonus: 4,
                },
                GhostTimingProfile {
                    push_pull_ticks: 6,
                    max_abs_push_pull: 60,
                    humanize_max_ticks: 8,
                    swing_ratio_bp: 5_200,
                    duration_ticks: 120,
                },
                7_800,
                6,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 3,
                        probability_bp: 9_000,
                        velocity_bias: 3,
                        extra_push_pull_ticks: -4,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 1,
                        sixteenth_step: 3,
                        probability_bp: 7_500,
                        velocity_bias: -2,
                        extra_push_pull_ticks: 6,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 1,
                        probability_bp: 6_500,
                        velocity_bias: -3,
                        extra_push_pull_ticks: 4,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 3,
                        probability_bp: 8_800,
                        velocity_bias: 4,
                        extra_push_pull_ticks: -5,
                    },
                ],
            ),
            GhostStylePreset::FunkShuffle => (
                GhostVelocityProfile {
                    min_velocity: 20,
                    max_velocity: 50,
                    primary_ratio_bp: 3_600,
                    velocity_jitter: 7,
                    accent_last_before_backbeat_bonus: 6,
                },
                GhostTimingProfile {
                    push_pull_ticks: 12,
                    max_abs_push_pull: 80,
                    humanize_max_ticks: 12,
                    swing_ratio_bp: 5_800,
                    duration_ticks: 110,
                },
                8_600,
                8,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 1,
                        probability_bp: 6_000,
                        velocity_bias: -2,
                        extra_push_pull_ticks: 6,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 3,
                        probability_bp: 9_200,
                        velocity_bias: 4,
                        extra_push_pull_ticks: 2,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 1,
                        sixteenth_step: 1,
                        probability_bp: 7_000,
                        velocity_bias: 0,
                        extra_push_pull_ticks: 8,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 1,
                        sixteenth_step: 3,
                        probability_bp: 8_500,
                        velocity_bias: 3,
                        extra_push_pull_ticks: 4,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 1,
                        probability_bp: 6_800,
                        velocity_bias: -3,
                        extra_push_pull_ticks: 6,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 3,
                        probability_bp: 9_100,
                        velocity_bias: 5,
                        extra_push_pull_ticks: 0,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 3,
                        sixteenth_step: 1,
                        probability_bp: 7_200,
                        velocity_bias: 1,
                        extra_push_pull_ticks: 6,
                    },
                ],
            ),
            GhostStylePreset::JazzBrush => (
                GhostVelocityProfile {
                    min_velocity: 14,
                    max_velocity: 36,
                    primary_ratio_bp: 2_800,
                    velocity_jitter: 6,
                    accent_last_before_backbeat_bonus: 2,
                },
                GhostTimingProfile {
                    push_pull_ticks: 18,
                    max_abs_push_pull: 90,
                    humanize_max_ticks: 16,
                    swing_ratio_bp: 6_600,
                    duration_ticks: 180,
                },
                6_500,
                6,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 2,
                        probability_bp: 7_000,
                        velocity_bias: -2,
                        extra_push_pull_ticks: 10,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 1,
                        sixteenth_step: 3,
                        probability_bp: 7_500,
                        velocity_bias: 2,
                        extra_push_pull_ticks: 12,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 2,
                        probability_bp: 6_800,
                        velocity_bias: -1,
                        extra_push_pull_ticks: 8,
                    },
                ],
            ),
            GhostStylePreset::NeoSoulLaidBack => (
                GhostVelocityProfile {
                    min_velocity: 16,
                    max_velocity: 44,
                    primary_ratio_bp: 3_200,
                    velocity_jitter: 6,
                    accent_last_before_backbeat_bonus: 5,
                },
                GhostTimingProfile {
                    push_pull_ticks: 24,
                    max_abs_push_pull: 96,
                    humanize_max_ticks: 14,
                    swing_ratio_bp: 6_100,
                    duration_ticks: 140,
                },
                7_400,
                6,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 3,
                        probability_bp: 8_800,
                        velocity_bias: 2,
                        extra_push_pull_ticks: 16,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 1,
                        sixteenth_step: 2,
                        probability_bp: 6_400,
                        velocity_bias: -2,
                        extra_push_pull_ticks: 20,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 3,
                        probability_bp: 8_600,
                        velocity_bias: 3,
                        extra_push_pull_ticks: 18,
                    },
                ],
            ),
            GhostStylePreset::GospelChop => (
                GhostVelocityProfile {
                    min_velocity: 22,
                    max_velocity: 54,
                    primary_ratio_bp: 4_000,
                    velocity_jitter: 8,
                    accent_last_before_backbeat_bonus: 7,
                },
                GhostTimingProfile {
                    push_pull_ticks: 4,
                    max_abs_push_pull: 64,
                    humanize_max_ticks: 7,
                    swing_ratio_bp: 5_400,
                    duration_ticks: 96,
                },
                9_000,
                10,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 1,
                        probability_bp: 7_500,
                        velocity_bias: 0,
                        extra_push_pull_ticks: -2,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 3,
                        probability_bp: 9_400,
                        velocity_bias: 5,
                        extra_push_pull_ticks: -4,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 1,
                        sixteenth_step: 1,
                        probability_bp: 8_000,
                        velocity_bias: 2,
                        extra_push_pull_ticks: 2,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 1,
                        probability_bp: 7_800,
                        velocity_bias: 1,
                        extra_push_pull_ticks: 0,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 3,
                        probability_bp: 9_200,
                        velocity_bias: 6,
                        extra_push_pull_ticks: -3,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 3,
                        sixteenth_step: 1,
                        probability_bp: 8_200,
                        velocity_bias: 3,
                        extra_push_pull_ticks: 2,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 3,
                        sixteenth_step: 2,
                        probability_bp: 6_800,
                        velocity_bias: -1,
                        extra_push_pull_ticks: 4,
                    },
                ],
            ),
            GhostStylePreset::RockLinear => (
                GhostVelocityProfile {
                    min_velocity: 20,
                    max_velocity: 46,
                    primary_ratio_bp: 3_400,
                    velocity_jitter: 4,
                    accent_last_before_backbeat_bonus: 3,
                },
                GhostTimingProfile {
                    push_pull_ticks: 0,
                    max_abs_push_pull: 48,
                    humanize_max_ticks: 5,
                    swing_ratio_bp: 5_000,
                    duration_ticks: 110,
                },
                7_000,
                4,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 3,
                        probability_bp: 8_000,
                        velocity_bias: 2,
                        extra_push_pull_ticks: 0,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 3,
                        probability_bp: 8_000,
                        velocity_bias: 2,
                        extra_push_pull_ticks: 0,
                    },
                ],
            ),
            GhostStylePreset::BreakbeatGhost => (
                GhostVelocityProfile {
                    min_velocity: 24,
                    max_velocity: 56,
                    primary_ratio_bp: 4_200,
                    velocity_jitter: 7,
                    accent_last_before_backbeat_bonus: 6,
                },
                GhostTimingProfile {
                    push_pull_ticks: -4,
                    max_abs_push_pull: 64,
                    humanize_max_ticks: 9,
                    swing_ratio_bp: 5_500,
                    duration_ticks: 100,
                },
                8_400,
                8,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 2,
                        probability_bp: 7_800,
                        velocity_bias: 2,
                        extra_push_pull_ticks: -4,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 3,
                        probability_bp: 8_600,
                        velocity_bias: 4,
                        extra_push_pull_ticks: -2,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 1,
                        sixteenth_step: 2,
                        probability_bp: 8_200,
                        velocity_bias: 1,
                        extra_push_pull_ticks: 0,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 3,
                        probability_bp: 8_900,
                        velocity_bias: 5,
                        extra_push_pull_ticks: -3,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 3,
                        sixteenth_step: 1,
                        probability_bp: 7_600,
                        velocity_bias: 0,
                        extra_push_pull_ticks: 2,
                    },
                ],
            ),
            GhostStylePreset::Custom => (
                GhostVelocityProfile {
                    min_velocity: 18,
                    max_velocity: 44,
                    primary_ratio_bp: 3_200,
                    velocity_jitter: 5,
                    accent_last_before_backbeat_bonus: 4,
                },
                GhostTimingProfile {
                    push_pull_ticks: 0,
                    max_abs_push_pull: 96,
                    humanize_max_ticks: 10,
                    swing_ratio_bp: 5_000,
                    duration_ticks: 120,
                },
                7_500,
                8,
                vec![
                    GhostSlotRule {
                        beat_offset_from_measure: 0,
                        sixteenth_step: 3,
                        probability_bp: 8_000,
                        velocity_bias: 2,
                        extra_push_pull_ticks: 0,
                    },
                    GhostSlotRule {
                        beat_offset_from_measure: 2,
                        sixteenth_step: 3,
                        probability_bp: 8_000,
                        velocity_bias: 2,
                        extra_push_pull_ticks: 0,
                    },
                ],
            ),
        };
        let filtered_slots: Vec<GhostSlotRule> = slots
            .into_iter()
            .filter(|s| s.beat_offset_from_measure < sig.numerator)
            .collect();
        Self {
            preset,
            time_signature: sig,
            velocity_profile: vel_prof,
            timing_profile: timing_prof,
            density_bp,
            max_ghosts_per_measure: max_per_m,
            anchor_to_backbeat: true,
            slot_rules: filtered_slots,
            seed,
            next_note_id: 100_000,
            track_id: 0,
            snare_midi_note: DrumVoiceRole::Snare.default_gm_note(),
        }
    }

    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        self.velocity_profile.validate()?;
        self.timing_profile.validate()?;
        if self.density_bp > BASIS_POINT_FULL {
            return Err(DrumGrooveError::InvalidDensity {
                density_bp: self.density_bp,
            });
        }
        if self.max_ghosts_per_measure > MAX_GHOSTS_PER_MEASURE {
            return Err(DrumGrooveError::InvalidGhostLimit {
                limit: self.max_ghosts_per_measure,
            });
        }
        for slot in &self.slot_rules {
            if slot.beat_offset_from_measure >= self.time_signature.numerator {
                return Err(DrumGrooveError::InvalidBeatTarget {
                    beat_index: slot.beat_offset_from_measure,
                    beats_per_measure: self.time_signature.numerator,
                });
            }
            if slot.sixteenth_step > 3 {
                return Err(DrumGrooveError::InvalidSubdivisionStep {
                    step: slot.sixteenth_step,
                });
            }
            if slot.probability_bp > BASIS_POINT_FULL {
                return Err(DrumGrooveError::InvalidDensity {
                    density_bp: slot.probability_bp,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostFillSummary {
    pub generated_notes: Vec<DrumNoteEvent>,
    pub measures_processed: u64,
    pub slots_evaluated: usize,
    pub slots_accepted: usize,
    pub slots_skipped_probability: usize,
    pub slots_skipped_measure_cap: usize,
    pub average_ghost_velocity: u8,
    pub min_ghost_velocity: u8,
    pub max_ghost_velocity: u8,
}

fn swing_offset_ticks(step: u8, sixteenth_ticks: u64, swing_ratio_bp: u32) -> i64 {
    if step % 2 == 1 && swing_ratio_bp > BASIS_POINT_HALF {
        let eighth_ticks = sixteenth_ticks.saturating_mul(2);
        let target_offset =
            (eighth_ticks.saturating_mul(u64::from(swing_ratio_bp))) / u64::from(BASIS_POINT_FULL);
        (target_offset as i64) - (sixteenth_ticks as i64)
    } else {
        0
    }
}

pub fn generate_ghost_notes(
    backbeats: &BackbeatDetectionResult,
    measure_count: u64,
    config: &GhostGenerationConfig,
) -> Result<GhostFillSummary, DrumGrooveError> {
    config.validate()?;
    if measure_count == 0 {
        return Err(DrumGrooveError::InvalidMeasureCount { count: 0 });
    }
    let sig = config.time_signature;
    let measure_ticks = sig.measure_ticks();
    let beat_ticks = sig.beat_ticks();
    let sixteenth_ticks = sig.sixteenth_ticks();

    let mut nearest_vel_by_measure: BTreeMap<u64, u8> = BTreeMap::new();
    for hit in &backbeats.primary_hits {
        let entry = nearest_vel_by_measure
            .entry(hit.measure_index)
            .or_insert(hit.velocity);
        if hit.velocity > *entry {
            *entry = hit.velocity;
        }
    }

    let mut generated_notes = Vec::new();
    let mut slots_evaluated = 0usize;
    let mut slots_accepted = 0usize;
    let mut slots_skipped_prob = 0usize;
    let mut slots_skipped_cap = 0usize;
    let mut next_id = config.next_note_id;
    let mut vel_sum = 0u64;
    let mut min_vel = MAX_VELOCITY;
    let mut max_vel = MIN_VELOCITY;

    for m in 0..measure_count {
        let has_backbeat = match backbeats.measure_stats.get(&m) {
            Some(s) => s.detected_hits > 0,
            None => false,
        };
        if config.anchor_to_backbeat && !has_backbeat {
            continue;
        }
        let ref_primary_vel = match nearest_vel_by_measure.get(&m) {
            Some(&v) => v,
            None => 104,
        };
        let mut accepted_in_measure = 0usize;
        for (slot_idx, slot) in config.slot_rules.iter().enumerate() {
            slots_evaluated += 1;
            if accepted_in_measure >= config.max_ghosts_per_measure {
                slots_skipped_cap += 1;
                continue;
            }
            let effective_prob = (u64::from(slot.probability_bp) * u64::from(config.density_bp))
                / u64::from(BASIS_POINT_FULL);
            let h_prob = deterministic_hash(config.seed, next_id, m, slot_idx as u64, 1);
            if u64::from(hash_to_bp(h_prob)) >= effective_prob {
                slots_skipped_prob += 1;
                continue;
            }

            let nominal_tick = m
                .saturating_mul(measure_ticks)
                .saturating_add(u64::from(slot.beat_offset_from_measure).saturating_mul(beat_ticks))
                .saturating_add(u64::from(slot.sixteenth_step).saturating_mul(sixteenth_ticks));
            let swing_delta = swing_offset_ticks(
                slot.sixteenth_step,
                sixteenth_ticks,
                config.timing_profile.swing_ratio_bp,
            );
            let h_time = deterministic_hash(config.seed, next_id, m, slot_idx as u64, 2);
            let humanize_delta =
                hash_to_signed_range(h_time, config.timing_profile.humanize_max_ticks);
            let total_delta = config
                .timing_profile
                .push_pull_ticks
                .saturating_add(slot.extra_push_pull_ticks)
                .saturating_add(swing_delta)
                .saturating_add(humanize_delta);
            let final_tick = if total_delta < 0 {
                nominal_tick.saturating_sub(total_delta.unsigned_abs())
            } else {
                nominal_tick.saturating_add(total_delta as u64)
            };

            let base_vel = ((u64::from(ref_primary_vel)
                * u64::from(config.velocity_profile.primary_ratio_bp))
                / u64::from(BASIS_POINT_FULL)) as i64;
            let lead_in_bonus = if slot.sixteenth_step == 3 {
                i64::from(config.velocity_profile.accent_last_before_backbeat_bonus)
            } else {
                0
            };
            let h_vel = deterministic_hash(config.seed, next_id, m, slot_idx as u64, 3);
            let jitter =
                hash_to_signed_range(h_vel, u64::from(config.velocity_profile.velocity_jitter));
            let raw_vel = base_vel
                .saturating_add(i64::from(slot.velocity_bias))
                .saturating_add(lead_in_bonus)
                .saturating_add(jitter);
            let (final_vel, _, _) = clamp_velocity_with_bounds(
                raw_vel,
                config.velocity_profile.min_velocity,
                config.velocity_profile.max_velocity,
            );

            let note = DrumNoteEvent {
                note_id: next_id,
                track_id: config.track_id,
                midi_note: config.snare_midi_note,
                voice_role: DrumVoiceRole::from_gm_midi_note(config.snare_midi_note),
                start_tick: final_tick,
                duration_ticks: config.timing_profile.duration_ticks,
                velocity: final_vel,
                channel: 9,
                is_ghost: true,
                accent_group_id: None,
                source_tag: NoteSourceTag::AutoGhost,
            };
            next_id = next_id.saturating_add(1);
            accepted_in_measure += 1;
            slots_accepted += 1;
            vel_sum = vel_sum.saturating_add(u64::from(final_vel));
            if final_vel < min_vel {
                min_vel = final_vel;
            }
            if final_vel > max_vel {
                max_vel = final_vel;
            }
            generated_notes.push(note);
        }
    }

    sort_notes_canonical(&mut generated_notes);
    let avg_vel = if generated_notes.is_empty() {
        0
    } else {
        (vel_sum / (generated_notes.len() as u64)) as u8
    };
    let (out_min, out_max) = if generated_notes.is_empty() {
        (0, 0)
    } else {
        (min_vel, max_vel)
    };

    Ok(GhostFillSummary {
        generated_notes,
        measures_processed: measure_count,
        slots_evaluated,
        slots_accepted,
        slots_skipped_probability: slots_skipped_prob,
        slots_skipped_measure_cap: slots_skipped_cap,
        average_ghost_velocity: avg_vel,
        min_ghost_velocity: out_min,
        max_ghost_velocity: out_max,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionPolicy {
    DropGhost,
    ShiftEarlier,
    ShiftLater,
    AttenuateGhost,
    PreferPrimary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionKind {
    SameVoiceOverlap,
    SnareFlamingRisk,
    KickMasking,
    OpenHiHatMasking,
    DuplicateTick,
    BoundaryOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionConfig {
    pub policy: CollisionPolicy,
    pub same_voice_min_gap_ticks: u64,
    pub snare_flam_window_ticks: u64,
    pub kick_mask_window_ticks: u64,
    pub hihat_open_window_ticks: u64,
    pub max_shift_ticks: u64,
    pub attenuate_factor_bp: u32,
    pub min_audible_velocity: u8,
    pub protect_primary_hits: bool,
    pub sequence_end_tick: Option<u64>,
}

impl CollisionConfig {
    pub fn default_strict() -> Self {
        Self {
            policy: CollisionPolicy::DropGhost,
            same_voice_min_gap_ticks: 90,
            snare_flam_window_ticks: 110,
            kick_mask_window_ticks: 45,
            hihat_open_window_ticks: 35,
            max_shift_ticks: 80,
            attenuate_factor_bp: 6_500,
            min_audible_velocity: 12,
            protect_primary_hits: true,
            sequence_end_tick: None,
        }
    }

    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        if self.same_voice_min_gap_ticks == 0 {
            return Err(DrumGrooveError::InvalidGapWindow {
                gap_ticks: self.same_voice_min_gap_ticks,
            });
        }
        if self.attenuate_factor_bp == 0 || self.attenuate_factor_bp > BASIS_POINT_FULL {
            return Err(DrumGrooveError::InvalidScalingRatio {
                ratio_bp: self.attenuate_factor_bp,
            });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.min_audible_velocity) {
            return Err(DrumGrooveError::InvalidVelocity {
                velocity: self.min_audible_velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionAction {
    Dropped,
    Shifted { from_tick: u64, to_tick: u64 },
    Attenuated { from_vel: u8, to_vel: u8 },
    KeptPrimary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionRecord {
    pub ghost_note_id: u64,
    pub blocker_note_id: Option<u64>,
    pub kind: CollisionKind,
    pub tick_distance: u64,
    pub action: CollisionAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionResolutionReport {
    pub resolved_notes: Vec<DrumNoteEvent>,
    pub records: Vec<CollisionRecord>,
    pub dropped_count: usize,
    pub shifted_count: usize,
    pub attenuated_count: usize,
    pub survived_ghost_count: usize,
}

fn detect_first_collision(
    ghost: &DrumNoteEvent,
    anchors: &[DrumNoteEvent],
    config: &CollisionConfig,
) -> Option<(Option<u64>, CollisionKind, u64)> {
    if let Some(end_limit) = config.sequence_end_tick
        && ghost.start_tick >= end_limit
    {
        return Some((
            None,
            CollisionKind::BoundaryOverflow,
            ghost.start_tick - end_limit,
        ));
    }
    for anchor in anchors {
        let dist = ghost.start_tick.abs_diff(anchor.start_tick);
        if dist == 0 && anchor.voice_role == ghost.voice_role {
            return Some((Some(anchor.note_id), CollisionKind::DuplicateTick, 0));
        }
        if anchor.voice_role == ghost.voice_role && dist < config.same_voice_min_gap_ticks {
            return Some((Some(anchor.note_id), CollisionKind::SameVoiceOverlap, dist));
        }
        if anchor.voice_role.is_snare_family()
            && ghost.voice_role.is_snare_family()
            && dist < config.snare_flam_window_ticks
        {
            return Some((Some(anchor.note_id), CollisionKind::SnareFlamingRisk, dist));
        }
        if anchor.voice_role == DrumVoiceRole::Kick && dist < config.kick_mask_window_ticks {
            return Some((Some(anchor.note_id), CollisionKind::KickMasking, dist));
        }
        if anchor.voice_role == DrumVoiceRole::HiHatOpen && dist < config.hihat_open_window_ticks {
            return Some((Some(anchor.note_id), CollisionKind::OpenHiHatMasking, dist));
        }
    }
    None
}

pub fn resolve_ghost_collisions(
    primary_notes: &[DrumNoteEvent],
    ghost_candidates: &[DrumNoteEvent],
    config: &CollisionConfig,
) -> Result<CollisionResolutionReport, DrumGrooveError> {
    validate_note_sequence(primary_notes)?;
    config.validate()?;
    let mut anchors: Vec<DrumNoteEvent> = primary_notes.to_vec();
    sort_notes_canonical(&mut anchors);

    let mut ghosts: Vec<DrumNoteEvent> = ghost_candidates.to_vec();
    sort_notes_canonical(&mut ghosts);

    let mut records = Vec::new();
    let mut dropped_count = 0usize;
    let mut shifted_count = 0usize;
    let mut attenuated_count = 0usize;
    let mut survived_ghost_count = 0usize;
    let mut resolved_notes = anchors.clone();

    for mut ghost in ghosts {
        match detect_first_collision(&ghost, &resolved_notes, config) {
            None => {
                survived_ghost_count += 1;
                resolved_notes.push(ghost);
            }
            Some((blocker_id, kind, dist)) => match config.policy {
                CollisionPolicy::DropGhost | CollisionPolicy::PreferPrimary => {
                    let action = if config.policy == CollisionPolicy::PreferPrimary
                        && config.protect_primary_hits
                    {
                        CollisionAction::KeptPrimary
                    } else {
                        CollisionAction::Dropped
                    };
                    records.push(CollisionRecord {
                        ghost_note_id: ghost.note_id,
                        blocker_note_id: blocker_id,
                        kind,
                        tick_distance: dist,
                        action,
                    });
                    dropped_count += 1;
                }
                CollisionPolicy::ShiftEarlier => {
                    let original_tick = ghost.start_tick;
                    let mut placed = false;
                    let mut step = 15u64;
                    while step <= config.max_shift_ticks {
                        if original_tick >= step {
                            ghost.start_tick = original_tick - step;
                            if detect_first_collision(&ghost, &resolved_notes, config).is_none() {
                                placed = true;
                                break;
                            }
                        }
                        step = step.saturating_add(15);
                    }
                    if placed {
                        ghost.source_tag = NoteSourceTag::CollisionShifted;
                        records.push(CollisionRecord {
                            ghost_note_id: ghost.note_id,
                            blocker_note_id: blocker_id,
                            kind,
                            tick_distance: dist,
                            action: CollisionAction::Shifted {
                                from_tick: original_tick,
                                to_tick: ghost.start_tick,
                            },
                        });
                        shifted_count += 1;
                        survived_ghost_count += 1;
                        resolved_notes.push(ghost);
                    } else {
                        records.push(CollisionRecord {
                            ghost_note_id: ghost.note_id,
                            blocker_note_id: blocker_id,
                            kind,
                            tick_distance: dist,
                            action: CollisionAction::Dropped,
                        });
                        dropped_count += 1;
                    }
                }
                CollisionPolicy::ShiftLater => {
                    let original_tick = ghost.start_tick;
                    let mut placed = false;
                    let mut step = 15u64;
                    while step <= config.max_shift_ticks {
                        ghost.start_tick = original_tick.saturating_add(step);
                        if detect_first_collision(&ghost, &resolved_notes, config).is_none() {
                            placed = true;
                            break;
                        }
                        step = step.saturating_add(15);
                    }
                    if placed {
                        ghost.source_tag = NoteSourceTag::CollisionShifted;
                        records.push(CollisionRecord {
                            ghost_note_id: ghost.note_id,
                            blocker_note_id: blocker_id,
                            kind,
                            tick_distance: dist,
                            action: CollisionAction::Shifted {
                                from_tick: original_tick,
                                to_tick: ghost.start_tick,
                            },
                        });
                        shifted_count += 1;
                        survived_ghost_count += 1;
                        resolved_notes.push(ghost);
                    } else {
                        records.push(CollisionRecord {
                            ghost_note_id: ghost.note_id,
                            blocker_note_id: blocker_id,
                            kind,
                            tick_distance: dist,
                            action: CollisionAction::Dropped,
                        });
                        dropped_count += 1;
                    }
                }
                CollisionPolicy::AttenuateGhost => {
                    let original_vel = ghost.velocity;
                    let scaled = (u64::from(original_vel) * u64::from(config.attenuate_factor_bp))
                        / u64::from(BASIS_POINT_FULL);
                    let new_vel = clamp_velocity(scaled as i64);
                    if new_vel < config.min_audible_velocity || kind == CollisionKind::DuplicateTick
                    {
                        records.push(CollisionRecord {
                            ghost_note_id: ghost.note_id,
                            blocker_note_id: blocker_id,
                            kind,
                            tick_distance: dist,
                            action: CollisionAction::Dropped,
                        });
                        dropped_count += 1;
                    } else {
                        ghost.velocity = new_vel;
                        records.push(CollisionRecord {
                            ghost_note_id: ghost.note_id,
                            blocker_note_id: blocker_id,
                            kind,
                            tick_distance: dist,
                            action: CollisionAction::Attenuated {
                                from_vel: original_vel,
                                to_vel: new_vel,
                            },
                        });
                        attenuated_count += 1;
                        survived_ghost_count += 1;
                        resolved_notes.push(ghost);
                    }
                }
            },
        }
    }

    sort_notes_canonical(&mut resolved_notes);
    Ok(CollisionResolutionReport {
        resolved_notes,
        records,
        dropped_count,
        shifted_count,
        attenuated_count,
        survived_ghost_count,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentGroupKind {
    BackbeatSnare,
    DownbeatKick,
    SyncopatedPush,
    FillCrescendo,
    HiHatPulse,
    GhostBed,
    Custom,
}

impl AccentGroupKind {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::BackbeatSnare => "反拍军鼓重音组",
            Self::DownbeatKick => "强拍底鼓重音组",
            Self::SyncopatedPush => "切分推动重音组",
            Self::FillCrescendo => "加花渐强重音组",
            Self::HiHatPulse => "踩镲脉冲重音组",
            Self::GhostBed => "幽灵音铺底组",
            Self::Custom => "自定义重音组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentScalingMode {
    ProportionalRatio { ratio_bp: u32 },
    AdditiveOffset { delta_vel: i16 },
    TargetPeakNormalize { target_peak: u8 },
    FloorCeilingClamp,
    SoftKneeCompress { threshold: u8, ratio_div_bp: u32 },
    LinearRamp { start_vel: u8, end_vel: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentGroupSpec {
    pub id: AccentGroupId,
    pub label: String,
    pub kind: AccentGroupKind,
    pub member_note_ids: BTreeSet<u64>,
    pub mode: AccentScalingMode,
    pub floor_vel: u8,
    pub ceiling_vel: u8,
    pub priority: u8,
    pub locked: bool,
    pub enabled: bool,
}

impl AccentGroupSpec {
    pub fn new(
        id: AccentGroupId,
        label: String,
        kind: AccentGroupKind,
        mode: AccentScalingMode,
    ) -> Result<Self, DrumGrooveError> {
        let spec = Self {
            id,
            label,
            kind,
            member_note_ids: BTreeSet::new(),
            mode,
            floor_vel: MIN_VELOCITY,
            ceiling_vel: MAX_VELOCITY,
            priority: 100,
            locked: false,
            enabled: true,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.floor_vel)
            || !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.ceiling_vel)
            || self.floor_vel > self.ceiling_vel
        {
            return Err(DrumGrooveError::InvalidVelocityRange {
                min_vel: self.floor_vel,
                max_vel: self.ceiling_vel,
            });
        }
        match self.mode {
            AccentScalingMode::ProportionalRatio { ratio_bp } => {
                if ratio_bp == 0 || ratio_bp > 40_000 {
                    return Err(DrumGrooveError::InvalidScalingRatio { ratio_bp });
                }
            }
            AccentScalingMode::TargetPeakNormalize { target_peak } => {
                if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&target_peak) {
                    return Err(DrumGrooveError::InvalidVelocity {
                        velocity: target_peak,
                    });
                }
            }
            AccentScalingMode::SoftKneeCompress {
                threshold,
                ratio_div_bp,
            } => {
                if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&threshold) {
                    return Err(DrumGrooveError::InvalidVelocity {
                        velocity: threshold,
                    });
                }
                if ratio_div_bp < BASIS_POINT_FULL || ratio_div_bp > 200_000 {
                    return Err(DrumGrooveError::InvalidScalingRatio {
                        ratio_bp: ratio_div_bp,
                    });
                }
            }
            AccentScalingMode::LinearRamp { start_vel, end_vel } => {
                if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&start_vel) {
                    return Err(DrumGrooveError::InvalidVelocity {
                        velocity: start_vel,
                    });
                }
                if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&end_vel) {
                    return Err(DrumGrooveError::InvalidVelocity { velocity: end_vel });
                }
            }
            AccentScalingMode::AdditiveOffset { .. } | AccentScalingMode::FloorCeilingClamp => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccentGroupRegistry {
    groups: BTreeMap<AccentGroupId, AccentGroupSpec>,
}

impl AccentGroupRegistry {
    pub fn new() -> Self {
        Self {
            groups: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, spec: AccentGroupSpec) -> Result<(), DrumGrooveError> {
        spec.validate()?;
        if self.groups.contains_key(&spec.id) {
            return Err(DrumGrooveError::DuplicateGroupId {
                group_id: spec.id.0,
            });
        }
        self.groups.insert(spec.id, spec);
        Ok(())
    }

    pub fn get(&self, id: AccentGroupId) -> Option<&AccentGroupSpec> {
        self.groups.get(&id)
    }

    pub fn get_mut(&mut self, id: AccentGroupId) -> Option<&mut AccentGroupSpec> {
        self.groups.get_mut(&id)
    }

    pub fn remove(&mut self, id: AccentGroupId) -> Result<AccentGroupSpec, DrumGrooveError> {
        let existing = match self.groups.get(&id) {
            Some(g) => g,
            None => {
                return Err(DrumGrooveError::GroupNotFound { group_id: id.0 });
            }
        };
        if existing.locked {
            return Err(DrumGrooveError::GroupLocked { group_id: id.0 });
        }
        match self.groups.remove(&id) {
            Some(g) => Ok(g),
            None => Err(DrumGrooveError::GroupNotFound { group_id: id.0 }),
        }
    }

    pub fn assign_notes(
        &mut self,
        id: AccentGroupId,
        note_ids: &[u64],
    ) -> Result<usize, DrumGrooveError> {
        let group = match self.groups.get_mut(&id) {
            Some(g) => g,
            None => {
                return Err(DrumGrooveError::GroupNotFound { group_id: id.0 });
            }
        };
        if group.locked {
            return Err(DrumGrooveError::GroupLocked { group_id: id.0 });
        }
        let mut added = 0usize;
        for &nid in note_ids {
            if group.member_note_ids.insert(nid) {
                added += 1;
            }
        }
        Ok(added)
    }

    pub fn set_locked(&mut self, id: AccentGroupId, locked: bool) -> Result<(), DrumGrooveError> {
        let group = match self.groups.get_mut(&id) {
            Some(g) => g,
            None => {
                return Err(DrumGrooveError::GroupNotFound { group_id: id.0 });
            }
        };
        group.locked = locked;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.groups.len()
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    pub fn all_groups(&self) -> &BTreeMap<AccentGroupId, AccentGroupSpec> {
        &self.groups
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupVelocityStats {
    pub group_id: AccentGroupId,
    pub note_count: usize,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub mean_velocity_x100: u32,
    pub clipped_low_count: usize,
    pub clipped_high_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentGroupApplyReport {
    pub updated_notes: Vec<DrumNoteEvent>,
    pub group_stats: BTreeMap<AccentGroupId, GroupVelocityStats>,
    pub total_notes_modified: usize,
    pub skipped_locked_groups: usize,
}

pub fn apply_accent_group_scaling(
    notes: &[DrumNoteEvent],
    registry: &AccentGroupRegistry,
) -> Result<AccentGroupApplyReport, DrumGrooveError> {
    validate_note_sequence(notes)?;
    let mut updated = notes.to_vec();
    let mut ordered_groups: Vec<&AccentGroupSpec> = registry.all_groups().values().collect();
    ordered_groups.sort_by_key(|g| (g.priority, g.id));

    let mut group_stats = BTreeMap::new();
    let mut total_modified = 0usize;
    let mut skipped_locked = 0usize;

    for group in ordered_groups {
        group.validate()?;
        if !group.enabled {
            continue;
        }
        if group.locked {
            skipped_locked += 1;
            continue;
        }
        let mut member_indices: Vec<usize> = Vec::new();
        for (idx, note) in updated.iter().enumerate() {
            let explicit_match = group.member_note_ids.contains(&note.note_id);
            let tag_match = note.accent_group_id == Some(group.id);
            if explicit_match || tag_match {
                member_indices.push(idx);
            }
        }
        if member_indices.is_empty() {
            continue;
        }
        member_indices.sort_by_key(|&i| (updated[i].start_tick, updated[i].note_id));

        let peak_vel = match member_indices.iter().map(|&i| updated[i].velocity).max() {
            Some(v) => v,
            None => 1,
        };
        let member_len = member_indices.len();
        let mut clipped_low = 0usize;
        let mut clipped_high = 0usize;
        let mut min_out = MAX_VELOCITY;
        let mut max_out = MIN_VELOCITY;
        let mut sum_out = 0u64;

        for (pos, &idx) in member_indices.iter().enumerate() {
            let old_vel = updated[idx].velocity;
            let raw_new: i64 = match group.mode {
                AccentScalingMode::ProportionalRatio { ratio_bp } => {
                    ((u64::from(old_vel) * u64::from(ratio_bp) + u64::from(BASIS_POINT_HALF))
                        / u64::from(BASIS_POINT_FULL)) as i64
                }
                AccentScalingMode::AdditiveOffset { delta_vel } => {
                    i64::from(old_vel).saturating_add(i64::from(delta_vel))
                }
                AccentScalingMode::TargetPeakNormalize { target_peak } => {
                    let denom = u64::from(peak_vel.max(1));
                    ((u64::from(old_vel) * u64::from(target_peak) + denom / 2) / denom) as i64
                }
                AccentScalingMode::FloorCeilingClamp => i64::from(old_vel),
                AccentScalingMode::SoftKneeCompress {
                    threshold,
                    ratio_div_bp,
                } => {
                    if old_vel <= threshold {
                        i64::from(old_vel)
                    } else {
                        let excess = u64::from(old_vel - threshold);
                        let compressed = (excess * u64::from(BASIS_POINT_FULL))
                            / u64::from(ratio_div_bp.max(BASIS_POINT_FULL));
                        i64::from(threshold).saturating_add(compressed as i64)
                    }
                }
                AccentScalingMode::LinearRamp { start_vel, end_vel } => {
                    if member_len <= 1 {
                        i64::from(end_vel)
                    } else {
                        let span = i64::from(end_vel) - i64::from(start_vel);
                        i64::from(start_vel) + (span * (pos as i64)) / ((member_len - 1) as i64)
                    }
                }
            };
            let (final_vel, hit_lo, hit_hi) =
                clamp_velocity_with_bounds(raw_new, group.floor_vel, group.ceiling_vel);
            if hit_lo {
                clipped_low += 1;
            }
            if hit_hi {
                clipped_high += 1;
            }
            if final_vel != old_vel {
                updated[idx].velocity = final_vel;
                if !updated[idx].is_ghost {
                    updated[idx].source_tag = NoteSourceTag::AccentScaled;
                }
                total_modified += 1;
            }
            updated[idx].accent_group_id = Some(group.id);
            sum_out = sum_out.saturating_add(u64::from(final_vel));
            if final_vel < min_out {
                min_out = final_vel;
            }
            if final_vel > max_out {
                max_out = final_vel;
            }
        }

        let mean_x100 = ((sum_out * 100) / (member_len as u64)) as u32;
        group_stats.insert(
            group.id,
            GroupVelocityStats {
                group_id: group.id,
                note_count: member_len,
                min_velocity: min_out,
                max_velocity: max_out,
                mean_velocity_x100: mean_x100,
                clipped_low_count: clipped_low,
                clipped_high_count: clipped_high,
            },
        );
    }

    sort_notes_canonical(&mut updated);
    Ok(AccentGroupApplyReport {
        updated_notes: updated,
        group_stats,
        total_notes_modified: total_modified,
        skipped_locked_groups: skipped_locked,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VelocityLayerKind {
    Ghost,
    Soft,
    MediumSoft,
    Medium,
    MediumHard,
    Hard,
    RimshotAccent,
}

impl VelocityLayerKind {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Ghost => "幽灵层",
            Self::Soft => "轻击层",
            Self::MediumSoft => "中轻层",
            Self::Medium => "中度层",
            Self::MediumHard => "中重层",
            Self::Hard => "重击层",
            Self::RimshotAccent => "边击强音层",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityLayerZone {
    pub id: VelocityLayerId,
    pub kind: VelocityLayerKind,
    pub label: String,
    pub input_min: u8,
    pub input_max: u8,
    pub output_min: u8,
    pub output_max: u8,
    pub crossfade_low: u8,
    pub crossfade_high: u8,
    pub round_robin_count: u8,
    pub articulation_code: u16,
    pub sample_gain_mdb: i32,
}

impl VelocityLayerZone {
    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.input_min)
            || !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.input_max)
            || self.input_min > self.input_max
        {
            return Err(DrumGrooveError::InvalidVelocityWindow {
                start: self.input_min,
                end: self.input_max,
            });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.output_min)
            || !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.output_max)
            || self.output_min > self.output_max
        {
            return Err(DrumGrooveError::InvalidVelocityRange {
                min_vel: self.output_min,
                max_vel: self.output_max,
            });
        }
        let width = self
            .input_max
            .saturating_sub(self.input_min)
            .saturating_add(1);
        if self.crossfade_low > width || self.crossfade_high > width {
            return Err(DrumGrooveError::InvalidCrossfade {
                zone_id: self.id.0,
                low: self.crossfade_low,
                high: self.crossfade_high,
            });
        }
        if self.round_robin_count == 0 {
            return Err(DrumGrooveError::InvalidRoundRobinCount {
                zone_id: self.id.0,
                count: 0,
            });
        }
        Ok(())
    }

    pub fn map_velocity_linear(&self, input_vel: u8) -> u8 {
        let clamped = input_vel.clamp(self.input_min, self.input_max);
        let in_span = u64::from(self.input_max.saturating_sub(self.input_min));
        if in_span == 0 {
            return self.output_max;
        }
        let rel = u64::from(clamped.saturating_sub(self.input_min));
        let out_span = u64::from(self.output_max.saturating_sub(self.output_min));
        let mapped = u64::from(self.output_min) + (rel * out_span + in_span / 2) / in_span;
        clamp_velocity(mapped as i64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KitLayerPreset {
    AcousticStudioKit,
    FunkDrySnareKit,
    RockPunchKit,
    JazzBrushKit,
    ElectronicTightKit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumKitLayerMap {
    pub kit_name: String,
    pub voices: BTreeMap<DrumVoiceRole, Vec<VelocityLayerZone>>,
}

fn default_snare_seven_layers(ghost_max: u8, rim_min: u8, rr: u8) -> Vec<VelocityLayerZone> {
    let g_max = ghost_max.clamp(20, 48);
    let r_min = rim_min.clamp(108, 124);
    let span = r_min.saturating_sub(g_max).saturating_sub(1);
    let step = (span / 5).max(8);
    let s1_end = g_max.saturating_add(step);
    let s2_end = s1_end.saturating_add(step);
    let s3_end = s2_end.saturating_add(step);
    let s4_end = s3_end.saturating_add(step);
    let s5_end = r_min.saturating_sub(1);
    vec![
        VelocityLayerZone {
            id: VelocityLayerId(0),
            kind: VelocityLayerKind::Ghost,
            label: "幽灵轻擦层".to_string(),
            input_min: 1,
            input_max: g_max,
            output_min: 12,
            output_max: g_max,
            crossfade_low: 0,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: 101,
            sample_gain_mdb: -900,
        },
        VelocityLayerZone {
            id: VelocityLayerId(1),
            kind: VelocityLayerKind::Soft,
            label: "轻击中心层".to_string(),
            input_min: g_max + 1,
            input_max: s1_end,
            output_min: g_max + 1,
            output_max: s1_end,
            crossfade_low: 4,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: 102,
            sample_gain_mdb: -550,
        },
        VelocityLayerZone {
            id: VelocityLayerId(2),
            kind: VelocityLayerKind::MediumSoft,
            label: "中轻击层".to_string(),
            input_min: s1_end + 1,
            input_max: s2_end,
            output_min: s1_end + 1,
            output_max: s2_end,
            crossfade_low: 4,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: 103,
            sample_gain_mdb: -300,
        },
        VelocityLayerZone {
            id: VelocityLayerId(3),
            kind: VelocityLayerKind::Medium,
            label: "中度均衡层".to_string(),
            input_min: s2_end + 1,
            input_max: s3_end,
            output_min: s2_end + 1,
            output_max: s3_end,
            crossfade_low: 4,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: 104,
            sample_gain_mdb: -100,
        },
        VelocityLayerZone {
            id: VelocityLayerId(4),
            kind: VelocityLayerKind::MediumHard,
            label: "中重击层".to_string(),
            input_min: s3_end + 1,
            input_max: s4_end,
            output_min: s3_end + 1,
            output_max: s4_end,
            crossfade_low: 4,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: 105,
            sample_gain_mdb: 0,
        },
        VelocityLayerZone {
            id: VelocityLayerId(5),
            kind: VelocityLayerKind::Hard,
            label: "强击爆裂层".to_string(),
            input_min: s4_end + 1,
            input_max: s5_end,
            output_min: s4_end + 1,
            output_max: s5_end,
            crossfade_low: 4,
            crossfade_high: 3,
            round_robin_count: rr,
            articulation_code: 106,
            sample_gain_mdb: 150,
        },
        VelocityLayerZone {
            id: VelocityLayerId(6),
            kind: VelocityLayerKind::RimshotAccent,
            label: "边击强音层".to_string(),
            input_min: r_min,
            input_max: 127,
            output_min: r_min,
            output_max: 127,
            crossfade_low: 3,
            crossfade_high: 0,
            round_robin_count: rr,
            articulation_code: 107,
            sample_gain_mdb: 300,
        },
    ]
}

fn default_four_layer_voice(art_base: u16, rr: u8) -> Vec<VelocityLayerZone> {
    vec![
        VelocityLayerZone {
            id: VelocityLayerId(0),
            kind: VelocityLayerKind::Soft,
            label: "轻击层".to_string(),
            input_min: 1,
            input_max: 42,
            output_min: 10,
            output_max: 42,
            crossfade_low: 0,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: art_base,
            sample_gain_mdb: -450,
        },
        VelocityLayerZone {
            id: VelocityLayerId(1),
            kind: VelocityLayerKind::Medium,
            label: "中度层".to_string(),
            input_min: 43,
            input_max: 84,
            output_min: 43,
            output_max: 84,
            crossfade_low: 4,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: art_base + 1,
            sample_gain_mdb: -150,
        },
        VelocityLayerZone {
            id: VelocityLayerId(2),
            kind: VelocityLayerKind::Hard,
            label: "重击层".to_string(),
            input_min: 85,
            input_max: 112,
            output_min: 85,
            output_max: 112,
            crossfade_low: 4,
            crossfade_high: 4,
            round_robin_count: rr,
            articulation_code: art_base + 2,
            sample_gain_mdb: 0,
        },
        VelocityLayerZone {
            id: VelocityLayerId(3),
            kind: VelocityLayerKind::RimshotAccent,
            label: "强音层".to_string(),
            input_min: 113,
            input_max: 127,
            output_min: 113,
            output_max: 127,
            crossfade_low: 4,
            crossfade_high: 0,
            round_robin_count: rr,
            articulation_code: art_base + 3,
            sample_gain_mdb: 200,
        },
    ]
}

impl DrumKitLayerMap {
    pub fn from_preset(preset: KitLayerPreset) -> Self {
        let (name, ghost_max, rim_min, rr) = match preset {
            KitLayerPreset::AcousticStudioKit => ("原声录音室鼓组", 36, 114, 4),
            KitLayerPreset::FunkDrySnareKit => ("放克干声军鼓组", 42, 110, 5),
            KitLayerPreset::RockPunchKit => ("摇滚冲击鼓组", 32, 108, 4),
            KitLayerPreset::JazzBrushKit => ("爵士扫鼓套组", 44, 120, 6),
            KitLayerPreset::ElectronicTightKit => ("电子紧凑鼓组", 30, 116, 2),
        };
        let mut voices = BTreeMap::new();
        voices.insert(
            DrumVoiceRole::Snare,
            default_snare_seven_layers(ghost_max, rim_min, rr),
        );
        voices.insert(
            DrumVoiceRole::SnareRimshot,
            default_snare_seven_layers(ghost_max, rim_min, rr),
        );
        voices.insert(DrumVoiceRole::Kick, default_four_layer_voice(201, rr));
        voices.insert(
            DrumVoiceRole::HiHatClosed,
            default_four_layer_voice(301, rr),
        );
        voices.insert(DrumVoiceRole::HiHatOpen, default_four_layer_voice(311, rr));
        voices.insert(DrumVoiceRole::TomHigh, default_four_layer_voice(401, rr));
        voices.insert(DrumVoiceRole::TomMid, default_four_layer_voice(411, rr));
        voices.insert(DrumVoiceRole::TomLow, default_four_layer_voice(421, rr));
        Self {
            kit_name: name.to_string(),
            voices,
        }
    }

    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        for (&voice, zones) in &self.voices {
            if zones.is_empty() {
                return Err(DrumGrooveError::EmptyLayerMap { voice });
            }
            if zones.len() > MAX_LAYERS_PER_VOICE {
                return Err(DrumGrooveError::TooManyLayers {
                    voice,
                    count: zones.len(),
                });
            }
            let mut sorted: Vec<&VelocityLayerZone> = zones.iter().collect();
            sorted.sort_by_key(|z| (z.input_min, z.input_max, z.id));
            let mut required_next = MIN_VELOCITY;
            for zone in sorted {
                zone.validate()?;
                if zone.input_min > required_next {
                    return Err(DrumGrooveError::LayerGapDetected {
                        voice,
                        missing_start: required_next,
                        missing_end: zone.input_min - 1,
                    });
                }
                if zone.input_min < required_next {
                    return Err(DrumGrooveError::LayerOverlapDetected {
                        voice,
                        overlap_start: zone.input_min,
                        overlap_end: required_next - 1,
                    });
                }
                required_next = zone.input_max.saturating_add(1);
            }
            if required_next <= MAX_VELOCITY {
                return Err(DrumGrooveError::LayerGapDetected {
                    voice,
                    missing_start: required_next,
                    missing_end: MAX_VELOCITY,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerMappingOutcome {
    pub note_id: u64,
    pub voice_role: DrumVoiceRole,
    pub layer_id: VelocityLayerId,
    pub layer_kind: VelocityLayerKind,
    pub input_velocity: u8,
    pub mapped_velocity: u8,
    pub primary_weight_bp: u32,
    pub adjacent_weight_bp: u32,
    pub adjacent_layer_id: Option<VelocityLayerId>,
    pub round_robin_slot: u8,
    pub articulation_code: u16,
    pub sample_gain_mdb: i32,
}

pub fn map_velocity_to_layer(
    note: &DrumNoteEvent,
    kit: &DrumKitLayerMap,
    rr_cursor: u64,
) -> Result<LayerMappingOutcome, DrumGrooveError> {
    if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&note.velocity) {
        return Err(DrumGrooveError::InvalidVelocity {
            velocity: note.velocity,
        });
    }
    let zones = match kit.voices.get(&note.voice_role) {
        Some(z) => z,
        None => match kit.voices.get(&DrumVoiceRole::Snare) {
            Some(fallback) => fallback,
            None => {
                return Err(DrumGrooveError::EmptyLayerMap {
                    voice: note.voice_role,
                });
            }
        },
    };
    let mut matched_idx: Option<usize> = None;
    for (idx, zone) in zones.iter().enumerate() {
        if note.velocity >= zone.input_min && note.velocity <= zone.input_max {
            matched_idx = Some(idx);
            break;
        }
    }
    let idx = match matched_idx {
        Some(i) => i,
        None => {
            return Err(DrumGrooveError::LayerGapDetected {
                voice: note.voice_role,
                missing_start: note.velocity,
                missing_end: note.velocity,
            });
        }
    };
    let zone = &zones[idx];
    let mapped_velocity = zone.map_velocity_linear(note.velocity);
    let mut adjacent_layer_id = None;
    let mut adjacent_weight_bp = 0u32;

    if zone.crossfade_low > 0
        && idx > 0
        && note.velocity < zone.input_min.saturating_add(zone.crossfade_low)
    {
        let dist = u32::from(note.velocity.saturating_sub(zone.input_min));
        let fade = u32::from(zone.crossfade_low);
        adjacent_weight_bp = ((fade.saturating_sub(dist)) * BASIS_POINT_HALF) / fade;
        adjacent_layer_id = Some(zones[idx - 1].id);
    } else if zone.crossfade_high > 0
        && idx + 1 < zones.len()
        && note.velocity > zone.input_max.saturating_sub(zone.crossfade_high)
    {
        let dist = u32::from(zone.input_max.saturating_sub(note.velocity));
        let fade = u32::from(zone.crossfade_high);
        adjacent_weight_bp = ((fade.saturating_sub(dist)) * BASIS_POINT_HALF) / fade;
        adjacent_layer_id = Some(zones[idx + 1].id);
    }
    let primary_weight_bp = BASIS_POINT_FULL.saturating_sub(adjacent_weight_bp);
    let rr_slot = (rr_cursor % u64::from(zone.round_robin_count.max(1))) as u8;

    Ok(LayerMappingOutcome {
        note_id: note.note_id,
        voice_role: note.voice_role,
        layer_id: zone.id,
        layer_kind: zone.kind,
        input_velocity: note.velocity,
        mapped_velocity,
        primary_weight_bp,
        adjacent_weight_bp,
        adjacent_layer_id,
        round_robin_slot: rr_slot,
        articulation_code: zone.articulation_code,
        sample_gain_mdb: zone.sample_gain_mdb,
    })
}

pub fn map_sequence_velocity_layers(
    notes: &[DrumNoteEvent],
    kit: &DrumKitLayerMap,
) -> Result<Vec<LayerMappingOutcome>, DrumGrooveError> {
    kit.validate()?;
    let mut rr_counters: BTreeMap<(DrumVoiceRole, VelocityLayerId), u64> = BTreeMap::new();
    let mut outcomes = Vec::with_capacity(notes.len());
    for note in notes {
        let initial = map_velocity_to_layer(note, kit, 0)?;
        let key = (note.voice_role, initial.layer_id);
        let cursor = match rr_counters.get(&key) {
            Some(&v) => v,
            None => 0,
        };
        let final_outcome = map_velocity_to_layer(note, kit, cursor)?;
        rr_counters.insert(key, cursor.saturating_add(1));
        outcomes.push(final_outcome);
    }
    Ok(outcomes)
}

pub fn layer_distribution_histogram(
    outcomes: &[LayerMappingOutcome],
) -> BTreeMap<VelocityLayerKind, usize> {
    let mut hist = BTreeMap::new();
    for out in outcomes {
        *hist.entry(out.layer_kind).or_insert(0) += 1;
    }
    hist
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumArticulationExportRow {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub midi_note: u8,
    pub voice_label_zh: &'static str,
    pub output_velocity: u8,
    pub layer_label_zh: &'static str,
    pub articulation_code: u16,
    pub is_ghost: bool,
    pub accent_group_id: Option<u64>,
    pub round_robin_slot: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumGrooveSpecPipelineConfig {
    pub backbeat_config: BackbeatRuleConfig,
    pub ghost_config: GhostGenerationConfig,
    pub collision_config: CollisionConfig,
    pub kit_layer_map: DrumKitLayerMap,
    pub measure_count: u64,
    pub auto_group_backbeats: bool,
    pub backbeat_group_mode: AccentScalingMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceDiffSummary {
    pub input_note_count: usize,
    pub output_note_count: usize,
    pub added_ghost_count: usize,
    pub dropped_collision_count: usize,
    pub shifted_ghost_count: usize,
    pub modified_accent_count: usize,
    pub input_digest: u64,
    pub output_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumGroovePipelineReport {
    pub backbeat_result: BackbeatDetectionResult,
    pub ghost_summary: GhostFillSummary,
    pub collision_report: CollisionResolutionReport,
    pub accent_report: AccentGroupApplyReport,
    pub layer_outcomes: Vec<LayerMappingOutcome>,
    pub layer_histogram: BTreeMap<VelocityLayerKind, usize>,
    pub export_rows: Vec<DrumArticulationExportRow>,
    pub diff_summary: SequenceDiffSummary,
}

pub fn run_drum_ghost_accent_pipeline(
    input_notes: &[DrumNoteEvent],
    config: &DrumGrooveSpecPipelineConfig,
    extra_registry: Option<&AccentGroupRegistry>,
) -> Result<DrumGroovePipelineReport, DrumGrooveError> {
    if input_notes.is_empty() {
        return Err(DrumGrooveError::EmptyNoteSequence);
    }
    validate_note_sequence(input_notes)?;
    config.kit_layer_map.validate()?;
    let input_digest = compute_sequence_digest(input_notes);

    let backbeat_result = detect_backbeat_primary_hits(input_notes, &config.backbeat_config)?;
    let ghost_summary =
        generate_ghost_notes(&backbeat_result, config.measure_count, &config.ghost_config)?;
    let collision_report = resolve_ghost_collisions(
        input_notes,
        &ghost_summary.generated_notes,
        &config.collision_config,
    )?;

    let mut registry = match extra_registry {
        Some(r) => r.clone(),
        None => AccentGroupRegistry::new(),
    };
    if config.auto_group_backbeats && !backbeat_result.primary_note_ids.is_empty() {
        let auto_id = AccentGroupId(1);
        if registry.get(auto_id).is_none() {
            let mut spec = AccentGroupSpec::new(
                auto_id,
                "自动反拍军鼓组".to_string(),
                AccentGroupKind::BackbeatSnare,
                config.backbeat_group_mode,
            )?;
            spec.member_note_ids = backbeat_result.primary_note_ids.clone();
            registry.insert(spec)?;
        }
    }

    let accent_report = apply_accent_group_scaling(&collision_report.resolved_notes, &registry)?;
    let layer_outcomes =
        map_sequence_velocity_layers(&accent_report.updated_notes, &config.kit_layer_map)?;
    let layer_histogram = layer_distribution_histogram(&layer_outcomes);

    let mut export_rows = Vec::with_capacity(accent_report.updated_notes.len());
    for (note, outcome) in accent_report
        .updated_notes
        .iter()
        .zip(layer_outcomes.iter())
    {
        export_rows.push(DrumArticulationExportRow {
            note_id: note.note_id,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            midi_note: note.midi_note,
            voice_label_zh: note.voice_role.display_zh(),
            output_velocity: outcome.mapped_velocity,
            layer_label_zh: outcome.layer_kind.display_zh(),
            articulation_code: outcome.articulation_code,
            is_ghost: note.is_ghost,
            accent_group_id: note.accent_group_id.map(|g| g.0),
            round_robin_slot: outcome.round_robin_slot,
        });
    }

    let output_digest = compute_sequence_digest(&accent_report.updated_notes);
    let diff_summary = SequenceDiffSummary {
        input_note_count: input_notes.len(),
        output_note_count: accent_report.updated_notes.len(),
        added_ghost_count: collision_report.survived_ghost_count,
        dropped_collision_count: collision_report.dropped_count,
        shifted_ghost_count: collision_report.shifted_count,
        modified_accent_count: accent_report.total_notes_modified,
        input_digest,
        output_digest,
    };

    Ok(DrumGroovePipelineReport {
        backbeat_result,
        ghost_summary,
        collision_report,
        accent_report,
        layer_outcomes,
        layer_histogram,
        export_rows,
        diff_summary,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: &'static str,
    pub message_zh: String,
    pub note_id: Option<u64>,
}

pub fn audit_resolved_sequence_invariants(
    notes: &[DrumNoteEvent],
    ghost_max_vel: u8,
    min_same_voice_gap_ticks: u64,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut last_tick_by_voice: BTreeMap<DrumVoiceRole, (u64, u64)> = BTreeMap::new();

    let mut sorted = notes.to_vec();
    sort_notes_canonical(&mut sorted);

    for note in &sorted {
        if !seen_ids.insert(note.note_id) {
            issues.push(ValidationIssue {
                code: "DUP_ID",
                message_zh: format!("存在重复音符编号 {}", note.note_id),
                note_id: Some(note.note_id),
            });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&note.velocity) {
            issues.push(ValidationIssue {
                code: "VEL_RANGE",
                message_zh: format!("音符 {} 力度超出合法范围：{}", note.note_id, note.velocity),
                note_id: Some(note.note_id),
            });
        }
        if note.is_ghost && note.velocity > ghost_max_vel {
            issues.push(ValidationIssue {
                code: "GHOST_TOO_LOUD",
                message_zh: format!(
                    "幽灵音 {} 力度 {} 超过上限 {}",
                    note.note_id, note.velocity, ghost_max_vel
                ),
                note_id: Some(note.note_id),
            });
        }
        if note.duration_ticks == 0 {
            issues.push(ValidationIssue {
                code: "ZERO_DUR",
                message_zh: format!("音符 {} 时值为 0", note.note_id),
                note_id: Some(note.note_id),
            });
        }
        if let Some(&(prev_tick, prev_id)) = last_tick_by_voice.get(&note.voice_role) {
            let gap = note.start_tick.saturating_sub(prev_tick);
            if gap < min_same_voice_gap_ticks && note.is_ghost {
                issues.push(ValidationIssue {
                    code: "GAP_VIOLATION",
                    message_zh: format!(
                        "幽灵音 {} 与前一音符 {} 同鼓件间隔过短：{} ticks",
                        note.note_id, prev_id, gap
                    ),
                    note_id: Some(note.note_id),
                });
            }
        }
        last_tick_by_voice.insert(note.voice_role, (note.start_tick, note.note_id));
    }
    issues
}

#[cfg(test)]
mod tests;
