use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const DEFAULT_PPQ: u32 = 960;
const DEFAULT_ACCIACCATURA_MAX_TICKS: u64 = 120;
const DEFAULT_ACCIACCATURA_MIN_TICKS: u64 = 30;
const DEFAULT_MIN_PRINCIPAL_REMAINING_TICKS: u64 = 60;
const DEFAULT_MAX_GRACE_CHAIN_LEN: usize = 8;
const DEFAULT_SLUR_CLEARANCE_SP_HUNDREDTHS: u32 = 35;
const MAX_DOT_COUNT: u8 = 3;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceNoteKind {
    Acciaccatura,
    Appoggiatura,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GracePlacement {
    PreBeat,
    OnBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceTiePolicy {
    PreservePrincipalTie,
    AvoidGraceIntoTie,
    SlurOverGraceGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieRole {
    None,
    Start,
    Continue,
    Stop,
    StartAndStop,
}

impl TieRole {
    pub fn has_incoming(self) -> bool {
        matches!(self, Self::Continue | Self::Stop | Self::StartAndStop)
    }

    pub fn has_outgoing(self) -> bool {
        matches!(self, Self::Start | Self::Continue | Self::StartAndStop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraceBorrowRatio {
    pub numerator: u32,
    pub denominator: u32,
}

impl GraceBorrowRatio {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, GraceNoteStealSpecError> {
        let ratio = Self {
            numerator,
            denominator,
        };
        validate_ratio(ratio)?;
        Ok(ratio)
    }

    pub fn acciaccatura_default() -> Self {
        Self {
            numerator: 1,
            denominator: 8,
        }
    }

    pub fn binary_appoggiatura() -> Self {
        Self {
            numerator: 1,
            denominator: 2,
        }
    }

    pub fn dotted_appoggiatura() -> Self {
        Self {
            numerator: 2,
            denominator: 3,
        }
    }

    pub fn double_dotted_appoggiatura() -> Self {
        Self {
            numerator: 3,
            denominator: 4,
        }
    }

    pub fn apply_to(self, duration_ticks: u64) -> u64 {
        let numer = u128::from(self.numerator);
        let denom = u128::from(self.denominator);
        let base = u128::from(duration_ticks);
        if denom == 0 {
            return 0;
        }
        ((base * numer) / denom) as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceNoteEntry {
    pub id: u64,
    pub pitch_midi: u8,
    pub velocity: u8,
    pub kind: GraceNoteKind,
    pub placement: GracePlacement,
    pub slashed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrincipalNoteSpan {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub dot_count: u8,
    pub tie_role: TieRole,
    pub prev_note_id: Option<u64>,
    pub prev_note_duration_ticks: u64,
    pub voice_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceStealPolicy {
    pub ppq: u32,
    pub acciaccatura_min_ticks: u64,
    pub acciaccatura_max_ticks: u64,
    pub acciaccatura_ratio: GraceBorrowRatio,
    pub appoggiatura_binary_ratio: GraceBorrowRatio,
    pub appoggiatura_dotted_ratio: GraceBorrowRatio,
    pub appoggiatura_double_dotted_ratio: GraceBorrowRatio,
    pub min_principal_remaining_ticks: u64,
    pub max_grace_chain_len: usize,
    pub tie_policy: GraceTiePolicy,
    pub default_min_slur_clearance_sp_hundredths: u32,
}

impl Default for GraceStealPolicy {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            acciaccatura_min_ticks: DEFAULT_ACCIACCATURA_MIN_TICKS,
            acciaccatura_max_ticks: DEFAULT_ACCIACCATURA_MAX_TICKS,
            acciaccatura_ratio: GraceBorrowRatio::acciaccatura_default(),
            appoggiatura_binary_ratio: GraceBorrowRatio::binary_appoggiatura(),
            appoggiatura_dotted_ratio: GraceBorrowRatio::dotted_appoggiatura(),
            appoggiatura_double_dotted_ratio: GraceBorrowRatio::double_dotted_appoggiatura(),
            min_principal_remaining_ticks: DEFAULT_MIN_PRINCIPAL_REMAINING_TICKS,
            max_grace_chain_len: DEFAULT_MAX_GRACE_CHAIN_LEN,
            tie_policy: GraceTiePolicy::PreservePrincipalTie,
            default_min_slur_clearance_sp_hundredths: DEFAULT_SLUR_CLEARANCE_SP_HUNDREDTHS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraceNoteStealSpecError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidBorrowRatio {
        numerator: u32,
        denominator: u32,
    },
    InvalidAcciaccaturaBounds {
        min_ticks: u64,
        max_ticks: u64,
    },
    InvalidMaxGraceChainLen {
        max_len: usize,
    },
    EmptyGraceChain,
    GraceChainTooLong {
        actual: usize,
        max_len: usize,
    },
    DuplicateGraceNoteId {
        id: u64,
    },
    InvalidMidiPitch {
        id: u64,
        pitch_midi: u8,
    },
    InvalidMidiVelocity {
        id: u64,
        velocity: u8,
    },
    UnsupportedDotCount {
        dot_count: u8,
    },
    ZeroPrincipalDuration {
        note_id: u64,
    },
    MissingPreviousNoteForPreBeat {
        note_id: u64,
    },
    InsufficientBorrowSource {
        source_note_id: u64,
        available_ticks: u64,
        requested_ticks: u64,
        min_remaining_ticks: u64,
    },
    PrincipalStartUnderflow {
        start_tick: u64,
        stolen_ticks: u64,
    },
    MixedGracePlacement {
        note_id: u64,
    },
    TieCollision {
        note_id: u64,
        tie_role: TieRole,
    },
    DurationConservationViolation {
        expected_ticks: u64,
        actual_ticks: u64,
    },
    GraceTimelineOverlap {
        first_id: u64,
        second_id: u64,
    },
}

impl fmt::Display for GraceNoteStealSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的每四分音符刻度值（PPQ）：{ppq}，必须大于 0")
            }
            Self::InvalidBorrowRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的倚音时值借用比例：{numerator}/{denominator}，须满足分母大于 0 且严格位于 (0, 1) 区间"
                )
            }
            Self::InvalidAcciaccaturaBounds {
                min_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "无效的短倚音刻度边界：最小 {min_ticks}，最大 {max_ticks}，须满足 0 < 最小 <= 最大"
                )
            }
            Self::InvalidMaxGraceChainLen { max_len } => {
                write!(f, "无效的倚音连串最大长度：{max_len}，必须大于 0")
            }
            Self::EmptyGraceChain => write!(f, "倚音序列不能为空"),
            Self::GraceChainTooLong { actual, max_len } => {
                write!(f, "倚音连串长度 {actual} 超过上限 {max_len}")
            }
            Self::DuplicateGraceNoteId { id } => {
                write!(f, "检测到重复的倚音标识符：{id}")
            }
            Self::InvalidMidiPitch { id, pitch_midi } => {
                write!(f, "倚音 {id} 的 MIDI 音高 {pitch_midi} 超出范围 0..=127")
            }
            Self::InvalidMidiVelocity { id, velocity } => {
                write!(f, "倚音 {id} 的 MIDI 力度 {velocity} 超出范围 1..=127")
            }
            Self::UnsupportedDotCount { dot_count } => {
                write!(f, "不支持的附点数量：{dot_count}，当前仅支持 0..=3")
            }
            Self::ZeroPrincipalDuration { note_id } => {
                write!(f, "主音符 {note_id} 的时值必须大于 0")
            }
            Self::MissingPreviousNoteForPreBeat { note_id } => {
                write!(f, "主音符 {note_id} 的拍前倚音缺少可借用的前一音符")
            }
            Self::InsufficientBorrowSource {
                source_note_id,
                available_ticks,
                requested_ticks,
                min_remaining_ticks,
            } => {
                write!(
                    f,
                    "音符 {source_note_id} 可用时值不足：总长 {available_ticks}，拟借用 {requested_ticks}，至少须保留 {min_remaining_ticks}"
                )
            }
            Self::PrincipalStartUnderflow {
                start_tick,
                stolen_ticks,
            } => {
                write!(
                    f,
                    "拍前倚音起点下溢：主音符起点 {start_tick} 小于拟前移时值 {stolen_ticks}"
                )
            }
            Self::MixedGracePlacement { note_id } => {
                write!(f, "主音符 {note_id} 的同一倚音连串禁止混用拍前与拍上定位")
            }
            Self::TieCollision { note_id, tie_role } => {
                write!(
                    f,
                    "倚音与主音符 {note_id} 的延音线状态 {:?} 冲突，已按严格回避策略拦截",
                    tie_role
                )
            }
            Self::DurationConservationViolation {
                expected_ticks,
                actual_ticks,
            } => {
                write!(
                    f,
                    "时值守恒校验失败：期望 {expected_ticks} ticks，实际 {actual_ticks} ticks"
                )
            }
            Self::GraceTimelineOverlap {
                first_id,
                second_id,
            } => {
                write!(f, "倚音 {first_id} 与倚音 {second_id} 的时间区间发生重叠")
            }
        }
    }
}

impl Error for GraceNoteStealSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedGraceNote {
    pub id: u64,
    pub pitch_midi: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub kind: GraceNoteKind,
    pub placement: GracePlacement,
    pub slashed: bool,
    pub borrowed_from_note_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DottedSplitSegment {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub dot_count: u8,
    pub is_tied_to_next: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TieAvoidanceRecord {
    pub note_id: u64,
    pub original_tie_role: TieRole,
    pub adjusted_tie_role: TieRole,
    pub slur_clearance_sp_hundredths: u32,
    pub avoided_tie_overlap: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceResolutionPlan {
    pub principal_note_id: u64,
    pub principal_original_start_tick: u64,
    pub principal_original_duration_ticks: u64,
    pub principal_resolved_start_tick: u64,
    pub principal_resolved_duration_ticks: u64,
    pub prev_note_original_duration_ticks: Option<u64>,
    pub prev_note_adjusted_duration_ticks: Option<u64>,
    pub total_stolen_ticks: u64,
    pub placement: GracePlacement,
    pub grace_notes: Vec<ResolvedGraceNote>,
    pub dotted_split_segments: Vec<DottedSplitSegment>,
    pub tie_avoidance_records: Vec<TieAvoidanceRecord>,
    pub grace_by_id: BTreeMap<u64, ResolvedGraceNote>,
    pub used_voice_indices: BTreeSet<u8>,
}

pub fn validate_ratio(ratio: GraceBorrowRatio) -> Result<(), GraceNoteStealSpecError> {
    if ratio.denominator == 0 || ratio.numerator == 0 || ratio.numerator >= ratio.denominator {
        return Err(GraceNoteStealSpecError::InvalidBorrowRatio {
            numerator: ratio.numerator,
            denominator: ratio.denominator,
        });
    }
    Ok(())
}

pub fn validate_policy(policy: &GraceStealPolicy) -> Result<(), GraceNoteStealSpecError> {
    if policy.ppq == 0 {
        return Err(GraceNoteStealSpecError::InvalidPpq { ppq: policy.ppq });
    }
    if policy.acciaccatura_min_ticks == 0
        || policy.acciaccatura_min_ticks > policy.acciaccatura_max_ticks
    {
        return Err(GraceNoteStealSpecError::InvalidAcciaccaturaBounds {
            min_ticks: policy.acciaccatura_min_ticks,
            max_ticks: policy.acciaccatura_max_ticks,
        });
    }
    if policy.max_grace_chain_len == 0 {
        return Err(GraceNoteStealSpecError::InvalidMaxGraceChainLen {
            max_len: policy.max_grace_chain_len,
        });
    }
    validate_ratio(policy.acciaccatura_ratio)?;
    validate_ratio(policy.appoggiatura_binary_ratio)?;
    validate_ratio(policy.appoggiatura_dotted_ratio)?;
    validate_ratio(policy.appoggiatura_double_dotted_ratio)?;
    Ok(())
}

pub fn choose_appoggiatura_ratio(
    dot_count: u8,
    policy: &GraceStealPolicy,
) -> Result<GraceBorrowRatio, GraceNoteStealSpecError> {
    match dot_count {
        0 => Ok(policy.appoggiatura_binary_ratio),
        1 => Ok(policy.appoggiatura_dotted_ratio),
        2 | 3 => Ok(policy.appoggiatura_double_dotted_ratio),
        _ => Err(GraceNoteStealSpecError::UnsupportedDotCount { dot_count }),
    }
}

pub fn split_dotted_duration(
    start_tick: u64,
    duration_ticks: u64,
    dot_count: u8,
) -> Result<Vec<DottedSplitSegment>, GraceNoteStealSpecError> {
    if dot_count > MAX_DOT_COUNT {
        return Err(GraceNoteStealSpecError::UnsupportedDotCount { dot_count });
    }
    if duration_ticks == 0 {
        return Ok(Vec::new());
    }
    if dot_count == 0 {
        return Ok(vec![DottedSplitSegment {
            start_tick,
            duration_ticks,
            dot_count: 0,
            is_tied_to_next: false,
        }]);
    }
    let parts_count = usize::from(dot_count) + 1;
    let total_weight = (1u64 << parts_count) - 1;
    let mut raw_lengths = Vec::with_capacity(parts_count);
    let mut assigned = 0u64;
    for idx in 0..parts_count {
        let weight = 1u64 << (parts_count - 1 - idx);
        let len =
            ((u128::from(duration_ticks) * u128::from(weight)) / u128::from(total_weight)) as u64;
        raw_lengths.push(len);
        assigned = assigned.saturating_add(len);
    }
    let remainder = duration_ticks.saturating_sub(assigned);
    if remainder > 0
        && let Some(first) = raw_lengths.first_mut()
    {
        *first = first.saturating_add(remainder);
    }
    let mut segments = Vec::with_capacity(parts_count);
    let mut cursor = start_tick;
    let non_zero: Vec<u64> = raw_lengths.into_iter().filter(|len| *len > 0).collect();
    let last_idx = non_zero.len().saturating_sub(1);
    for (idx, seg_len) in non_zero.into_iter().enumerate() {
        segments.push(DottedSplitSegment {
            start_tick: cursor,
            duration_ticks: seg_len,
            dot_count: 0,
            is_tied_to_next: idx < last_idx,
        });
        cursor = cursor.saturating_add(seg_len);
    }
    Ok(segments)
}

fn compute_total_steal_ticks(
    source_duration_ticks: u64,
    source_dot_count: u8,
    grace_chain: &[GraceNoteEntry],
    policy: &GraceStealPolicy,
) -> Result<u64, GraceNoteStealSpecError> {
    let has_appoggiatura = grace_chain
        .iter()
        .any(|entry| entry.kind == GraceNoteKind::Appoggiatura);
    if has_appoggiatura {
        let ratio = choose_appoggiatura_ratio(source_dot_count, policy)?;
        let requested = ratio.apply_to(source_duration_ticks);
        Ok(requested.max(grace_chain.len() as u64))
    } else {
        let raw_ratio_ticks = policy.acciaccatura_ratio.apply_to(source_duration_ticks);
        let clamped_single =
            raw_ratio_ticks.clamp(policy.acciaccatura_min_ticks, policy.acciaccatura_max_ticks);
        let scaled = clamped_single.saturating_mul(grace_chain.len() as u64);
        let cap = policy
            .acciaccatura_max_ticks
            .saturating_mul(grace_chain.len().min(2) as u64);
        Ok(scaled.min(cap).max(grace_chain.len() as u64))
    }
}

fn distribute_ticks(total_ticks: u64, count: usize) -> Vec<u64> {
    let denom = count as u64;
    let base = total_ticks / denom;
    let remainder = total_ticks % denom;
    let mut result = Vec::with_capacity(count);
    for idx in 0..count {
        let extra = if (idx as u64) < remainder { 1 } else { 0 };
        result.push(base + extra);
    }
    result
}

fn evaluate_tie_avoidance(
    principal: &PrincipalNoteSpan,
    placement: GracePlacement,
    policy: &GraceStealPolicy,
) -> Result<Vec<TieAvoidanceRecord>, GraceNoteStealSpecError> {
    let mut records = Vec::new();
    let base_clearance = policy.default_min_slur_clearance_sp_hundredths;
    if placement == GracePlacement::OnBeat && principal.tie_role.has_incoming() {
        match policy.tie_policy {
            GraceTiePolicy::AvoidGraceIntoTie => {
                return Err(GraceNoteStealSpecError::TieCollision {
                    note_id: principal.note_id,
                    tie_role: principal.tie_role,
                });
            }
            GraceTiePolicy::PreservePrincipalTie => {
                records.push(TieAvoidanceRecord {
                    note_id: principal.note_id,
                    original_tie_role: principal.tie_role,
                    adjusted_tie_role: principal.tie_role,
                    slur_clearance_sp_hundredths: base_clearance.saturating_add(25),
                    avoided_tie_overlap: true,
                    reason: String::from(
                        "拍上倚音落于延音终点，已保留原延音线并抬升圆滑线避让间距",
                    ),
                });
            }
            GraceTiePolicy::SlurOverGraceGroup => {
                records.push(TieAvoidanceRecord {
                    note_id: principal.note_id,
                    original_tie_role: principal.tie_role,
                    adjusted_tie_role: principal.tie_role,
                    slur_clearance_sp_hundredths: base_clearance.saturating_add(35),
                    avoided_tie_overlap: true,
                    reason: String::from("已将倚音群与延音主音符纳入统一圆滑线并增加纵向避让净空"),
                });
            }
        }
    } else if placement == GracePlacement::OnBeat && principal.tie_role.has_outgoing() {
        records.push(TieAvoidanceRecord {
            note_id: principal.note_id,
            original_tie_role: principal.tie_role,
            adjusted_tie_role: principal.tie_role,
            slur_clearance_sp_hundredths: base_clearance.saturating_add(20),
            avoided_tie_overlap: true,
            reason: String::from("主音符含向后延音线，已将倚音借用限定于首段切片并避开延音起点"),
        });
    } else if placement == GracePlacement::PreBeat && principal.tie_role.has_incoming() {
        records.push(TieAvoidanceRecord {
            note_id: principal.note_id,
            original_tie_role: principal.tie_role,
            adjusted_tie_role: principal.tie_role,
            slur_clearance_sp_hundredths: base_clearance.saturating_add(15),
            avoided_tie_overlap: true,
            reason: String::from("拍前倚音插入延音线之间，已预留水平与纵向连线避让净空"),
        });
    }
    Ok(records)
}

pub fn resolve_grace_steal_time(
    principal: &PrincipalNoteSpan,
    grace_chain: &[GraceNoteEntry],
    policy: &GraceStealPolicy,
) -> Result<GraceResolutionPlan, GraceNoteStealSpecError> {
    validate_policy(policy)?;
    if principal.duration_ticks == 0 {
        return Err(GraceNoteStealSpecError::ZeroPrincipalDuration {
            note_id: principal.note_id,
        });
    }
    if principal.dot_count > MAX_DOT_COUNT {
        return Err(GraceNoteStealSpecError::UnsupportedDotCount {
            dot_count: principal.dot_count,
        });
    }
    if grace_chain.is_empty() {
        return Err(GraceNoteStealSpecError::EmptyGraceChain);
    }
    if grace_chain.len() > policy.max_grace_chain_len {
        return Err(GraceNoteStealSpecError::GraceChainTooLong {
            actual: grace_chain.len(),
            max_len: policy.max_grace_chain_len,
        });
    }
    let placement = grace_chain[0].placement;
    let mut seen_ids = BTreeSet::new();
    for entry in grace_chain {
        if !seen_ids.insert(entry.id) {
            return Err(GraceNoteStealSpecError::DuplicateGraceNoteId { id: entry.id });
        }
        if entry.pitch_midi > MAX_MIDI_PITCH {
            return Err(GraceNoteStealSpecError::InvalidMidiPitch {
                id: entry.id,
                pitch_midi: entry.pitch_midi,
            });
        }
        if entry.velocity == 0 || entry.velocity > MAX_MIDI_VELOCITY {
            return Err(GraceNoteStealSpecError::InvalidMidiVelocity {
                id: entry.id,
                velocity: entry.velocity,
            });
        }
        if entry.placement != placement {
            return Err(GraceNoteStealSpecError::MixedGracePlacement {
                note_id: principal.note_id,
            });
        }
    }

    let tie_avoidance_records = evaluate_tie_avoidance(principal, placement, policy)?;

    let (
        borrowed_from_id,
        principal_resolved_start_tick,
        principal_resolved_duration_ticks,
        prev_note_original_duration_ticks,
        prev_note_adjusted_duration_ticks,
        total_stolen_ticks,
        grace_start_tick,
    ) = match placement {
        GracePlacement::OnBeat => {
            let stolen = compute_total_steal_ticks(
                principal.duration_ticks,
                principal.dot_count,
                grace_chain,
                policy,
            )?;
            let min_needed = stolen.saturating_add(policy.min_principal_remaining_ticks);
            if principal.duration_ticks < min_needed {
                return Err(GraceNoteStealSpecError::InsufficientBorrowSource {
                    source_note_id: principal.note_id,
                    available_ticks: principal.duration_ticks,
                    requested_ticks: stolen,
                    min_remaining_ticks: policy.min_principal_remaining_ticks,
                });
            }
            let remaining = principal.duration_ticks - stolen;
            let resolved_start = principal.start_tick.saturating_add(stolen);
            (
                principal.note_id,
                resolved_start,
                remaining,
                None,
                None,
                stolen,
                principal.start_tick,
            )
        }
        GracePlacement::PreBeat => {
            let Some(prev_id) = principal.prev_note_id else {
                return Err(GraceNoteStealSpecError::MissingPreviousNoteForPreBeat {
                    note_id: principal.note_id,
                });
            };
            let stolen = compute_total_steal_ticks(
                principal.prev_note_duration_ticks,
                0,
                grace_chain,
                policy,
            )?;
            let min_needed = stolen.saturating_add(policy.min_principal_remaining_ticks);
            if principal.prev_note_duration_ticks < min_needed {
                return Err(GraceNoteStealSpecError::InsufficientBorrowSource {
                    source_note_id: prev_id,
                    available_ticks: principal.prev_note_duration_ticks,
                    requested_ticks: stolen,
                    min_remaining_ticks: policy.min_principal_remaining_ticks,
                });
            }
            if principal.start_tick < stolen {
                return Err(GraceNoteStealSpecError::PrincipalStartUnderflow {
                    start_tick: principal.start_tick,
                    stolen_ticks: stolen,
                });
            }
            let prev_remaining = principal.prev_note_duration_ticks - stolen;
            let start = principal.start_tick - stolen;
            (
                prev_id,
                principal.start_tick,
                principal.duration_ticks,
                Some(principal.prev_note_duration_ticks),
                Some(prev_remaining),
                stolen,
                start,
            )
        }
    };

    let allocations = distribute_ticks(total_stolen_ticks, grace_chain.len());
    let mut grace_notes = Vec::with_capacity(grace_chain.len());
    let mut grace_by_id = BTreeMap::new();
    let mut cursor = grace_start_tick;
    for (entry, duration_ticks) in grace_chain.iter().zip(allocations.into_iter()) {
        let resolved = ResolvedGraceNote {
            id: entry.id,
            pitch_midi: entry.pitch_midi,
            velocity: entry.velocity,
            start_tick: cursor,
            duration_ticks,
            kind: entry.kind,
            placement: entry.placement,
            slashed: entry.slashed,
            borrowed_from_note_id: borrowed_from_id,
        };
        cursor = cursor.saturating_add(duration_ticks);
        grace_by_id.insert(resolved.id, resolved.clone());
        grace_notes.push(resolved);
    }

    let dotted_split_segments = split_dotted_duration(
        principal_resolved_start_tick,
        principal_resolved_duration_ticks,
        principal.dot_count,
    )?;

    let mut used_voice_indices = BTreeSet::new();
    used_voice_indices.insert(principal.voice_index);

    let plan = GraceResolutionPlan {
        principal_note_id: principal.note_id,
        principal_original_start_tick: principal.start_tick,
        principal_original_duration_ticks: principal.duration_ticks,
        principal_resolved_start_tick,
        principal_resolved_duration_ticks,
        prev_note_original_duration_ticks,
        prev_note_adjusted_duration_ticks,
        total_stolen_ticks,
        placement,
        grace_notes,
        dotted_split_segments,
        tie_avoidance_records,
        grace_by_id,
        used_voice_indices,
    };
    verify_plan_invariants(&plan)?;
    Ok(plan)
}

pub fn verify_plan_invariants(plan: &GraceResolutionPlan) -> Result<(), GraceNoteStealSpecError> {
    let grace_sum = plan
        .grace_notes
        .iter()
        .fold(0u64, |acc, note| acc.saturating_add(note.duration_ticks));
    if grace_sum != plan.total_stolen_ticks {
        return Err(GraceNoteStealSpecError::DurationConservationViolation {
            expected_ticks: plan.total_stolen_ticks,
            actual_ticks: grace_sum,
        });
    }
    match plan.placement {
        GracePlacement::OnBeat => {
            let conserved = plan
                .principal_resolved_duration_ticks
                .saturating_add(plan.total_stolen_ticks);
            if conserved != plan.principal_original_duration_ticks {
                return Err(GraceNoteStealSpecError::DurationConservationViolation {
                    expected_ticks: plan.principal_original_duration_ticks,
                    actual_ticks: conserved,
                });
            }
        }
        GracePlacement::PreBeat => {
            if let (Some(orig), Some(adj)) = (
                plan.prev_note_original_duration_ticks,
                plan.prev_note_adjusted_duration_ticks,
            ) {
                let conserved = adj.saturating_add(plan.total_stolen_ticks);
                if conserved != orig {
                    return Err(GraceNoteStealSpecError::DurationConservationViolation {
                        expected_ticks: orig,
                        actual_ticks: conserved,
                    });
                }
            }
        }
    }
    for pair in plan.grace_notes.windows(2) {
        let first_end = pair[0].start_tick.saturating_add(pair[0].duration_ticks);
        if first_end > pair[1].start_tick {
            return Err(GraceNoteStealSpecError::GraceTimelineOverlap {
                first_id: pair[0].id,
                second_id: pair[1].id,
            });
        }
    }
    let split_sum = plan
        .dotted_split_segments
        .iter()
        .fold(0u64, |acc, seg| acc.saturating_add(seg.duration_ticks));
    if split_sum != plan.principal_resolved_duration_ticks {
        return Err(GraceNoteStealSpecError::DurationConservationViolation {
            expected_ticks: plan.principal_resolved_duration_ticks,
            actual_ticks: split_sum,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
