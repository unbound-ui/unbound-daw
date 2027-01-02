use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransposeFoldError {
    InvalidMidiNote { note: i32 },
    InvalidPitchRange { low: u8, high: u8 },
    PitchRangeTooNarrow { width: u8, min_width: u8 },
    InvalidTransposeSemitones { semitones: i32, limit: i32 },
    InvalidVelocity { velocity: u8 },
    InvalidChannel { channel: u8 },
    UnmappedPitchDropped { source_note: u8, raw_target: i32 },
    EmptyRuleSet,
    DuplicateRuleKey { key: String },
    RuleNotFound { key: String },
    RuleLocked { key: String },
    InvalidAnchorNote { anchor: u8, low: u8, high: u8 },
    InvalidScaleMask { mask: u16 },
    BatchLimitExceeded { count: usize, max: usize },
    InvalidOctaveStep { step: u8 },
    InvalidRuleKey,
}

impl fmt::Display for TransposeFoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符号越界（{note}），必须在 0 到 127 之间")
            }
            Self::InvalidPitchRange { low, high } => {
                write!(
                    f,
                    "音域窗边界无效（下限 {low}，上限 {high}），下限不能大于上限且必须在 0 到 127 之间"
                )
            }
            Self::PitchRangeTooNarrow { width, min_width } => {
                write!(f, "音域窗跨度过窄（当前 {width}，至少需要 {min_width}）")
            }
            Self::InvalidTransposeSemitones { semitones, limit } => {
                write!(
                    f,
                    "移调半音数超出安全范围（当前 {semitones}，允许范围为 -{limit} 到 +{limit}）"
                )
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值无效（{velocity}），必须在 0 到 127 之间")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号无效（{channel}），必须在 0 到 15 之间")
            }
            Self::UnmappedPitchDropped {
                source_note,
                raw_target,
            } => {
                write!(
                    f,
                    "源音符 {source_note} 移调目标 {raw_target} 超出音域窗，已按策略拒绝或丢弃"
                )
            }
            Self::EmptyRuleSet => write!(f, "移调规则注册表不能为空"),
            Self::DuplicateRuleKey { key } => {
                write!(f, "移调规则键名已存在：{key}")
            }
            Self::RuleNotFound { key } => {
                write!(f, "未找到指定的移调规则：{key}")
            }
            Self::RuleLocked { key } => {
                write!(f, "移调规则已锁定，无法修改或删除：{key}")
            }
            Self::InvalidAnchorNote { anchor, low, high } => {
                write!(
                    f,
                    "锚点音符 {anchor} 必须位于目标音域窗 [{low}, {high}] 之内"
                )
            }
            Self::InvalidScaleMask { mask } => {
                write!(
                    f,
                    "音阶掩码无效（0x{mask:04x}），必须至少启用一个音级且仅使用低 12 位"
                )
            }
            Self::BatchLimitExceeded { count, max } => {
                write!(f, "批处理音符数量 {count} 超出单次安全上限 {max}")
            }
            Self::InvalidOctaveStep { step } => {
                write!(f, "八度折叠步长无效（{step}），必须大于 0 且不超过 48")
            }
            Self::InvalidRuleKey => write!(f, "移调规则键名不能为空或全为空白"),
        }
    }
}

impl Error for TransposeFoldError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchWindow {
    low: u8,
    high: u8,
}

impl PitchWindow {
    pub fn new(low: u8, high: u8) -> Result<Self, TransposeFoldError> {
        if low > 127 || high > 127 || low > high {
            return Err(TransposeFoldError::InvalidPitchRange { low, high });
        }
        Ok(Self { low, high })
    }

    pub fn full_midi() -> Self {
        Self { low: 0, high: 127 }
    }

    pub fn piano_88() -> Self {
        Self { low: 21, high: 108 }
    }

    pub fn bass_standard() -> Self {
        Self { low: 28, high: 67 }
    }

    pub fn vocal_alto() -> Self {
        Self { low: 55, high: 77 }
    }

    pub fn low(&self) -> u8 {
        self.low
    }

    pub fn high(&self) -> u8 {
        self.high
    }

    pub fn width(&self) -> u8 {
        self.high.saturating_sub(self.low)
    }

    pub fn contains(&self, note: i32) -> bool {
        note >= i32::from(self.low) && note <= i32::from(self.high)
    }

    pub fn contains_u8(&self, note: u8) -> bool {
        note >= self.low && note <= self.high
    }

    pub fn octave_count(&self, octave_step: u8) -> u8 {
        if octave_step == 0 {
            return 0;
        }
        self.width() / octave_step
    }

    pub fn validate_min_width(&self, min_width: u8) -> Result<(), TransposeFoldError> {
        let width = self.width();
        if width < min_width {
            return Err(TransposeFoldError::PitchRangeTooNarrow { width, min_width });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldBoundaryMode {
    OctaveFold,
    HardClamp,
    FoldThenClamp,
    ReflectBounce,
    DropOutOfRange,
    StrictError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NarrowWindowFallback {
    ClampNearest,
    ClampLow,
    ClampHigh,
    AnchorOctaveShift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchClassPreservation {
    Exact,
    NearestInScale { mask: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransposeFoldPolicy {
    pub semitones: i32,
    pub window: PitchWindow,
    pub boundary_mode: FoldBoundaryMode,
    pub narrow_fallback: NarrowWindowFallback,
    pub octave_step: u8,
    pub pitch_class_mode: PitchClassPreservation,
    pub anchor_note: Option<u8>,
    pub max_abs_semitones: i32,
    pub deduplicate_collisions: bool,
}

impl TransposeFoldPolicy {
    pub fn standard_octave_fold(semitones: i32, window: PitchWindow) -> Self {
        Self {
            semitones,
            window,
            boundary_mode: FoldBoundaryMode::OctaveFold,
            narrow_fallback: NarrowWindowFallback::ClampNearest,
            octave_step: 12,
            pitch_class_mode: PitchClassPreservation::Exact,
            anchor_note: None,
            max_abs_semitones: 120,
            deduplicate_collisions: false,
        }
    }

    pub fn standard_hard_clamp(semitones: i32, window: PitchWindow) -> Self {
        Self {
            semitones,
            window,
            boundary_mode: FoldBoundaryMode::HardClamp,
            narrow_fallback: NarrowWindowFallback::ClampNearest,
            octave_step: 12,
            pitch_class_mode: PitchClassPreservation::Exact,
            anchor_note: None,
            max_abs_semitones: 120,
            deduplicate_collisions: false,
        }
    }

    pub fn validate(&self) -> Result<(), TransposeFoldError> {
        if self.window.low() > 127
            || self.window.high() > 127
            || self.window.low() > self.window.high()
        {
            return Err(TransposeFoldError::InvalidPitchRange {
                low: self.window.low(),
                high: self.window.high(),
            });
        }
        if self.octave_step == 0 || self.octave_step > 48 {
            return Err(TransposeFoldError::InvalidOctaveStep {
                step: self.octave_step,
            });
        }
        let limit = self.max_abs_semitones.abs();
        if self.semitones.saturating_abs() > limit {
            return Err(TransposeFoldError::InvalidTransposeSemitones {
                semitones: self.semitones,
                limit,
            });
        }
        if let Some(anchor) = self.anchor_note
            && !self.window.contains_u8(anchor)
        {
            return Err(TransposeFoldError::InvalidAnchorNote {
                anchor,
                low: self.window.low(),
                high: self.window.high(),
            });
        }
        if let PitchClassPreservation::NearestInScale { mask } = self.pitch_class_mode {
            let valid_bits = mask & 0x0FFF;
            if valid_bits == 0 || (mask & !0x0FFF) != 0 {
                return Err(TransposeFoldError::InvalidScaleMask { mask });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryResolution {
    InRange,
    OctaveFolded {
        octaves_shifted: i32,
    },
    HardClamped {
        clamped_to: u8,
    },
    Reflected {
        bounces: u32,
    },
    FoldThenClamped {
        octaves_shifted: i32,
        clamped_to: u8,
    },
    ScaleAdjusted {
        pre_snap_note: u8,
    },
    Dropped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub tick: u64,
    pub duration_ticks: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), TransposeFoldError> {
        if self.note > 127 {
            return Err(TransposeFoldError::InvalidMidiNote {
                note: i32::from(self.note),
            });
        }
        if self.velocity > 127 {
            return Err(TransposeFoldError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        if self.channel > 15 {
            return Err(TransposeFoldError::InvalidChannel {
                channel: self.channel,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappedNoteResult {
    pub source_note: u8,
    pub raw_target: i32,
    pub mapped_note: Option<u8>,
    pub resolution: BoundaryResolution,
    pub pitch_class_preserved: bool,
    pub delta_from_raw: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchTransposeReport {
    pub kept_events: Vec<MidiNoteEvent>,
    pub dropped_ids: BTreeSet<u64>,
    pub in_range_count: usize,
    pub folded_count: usize,
    pub clamped_count: usize,
    pub reflected_count: usize,
    pub scale_adjusted_count: usize,
    pub collision_count: usize,
    pub histogram_by_note: BTreeMap<u8, usize>,
    pub resolution_counts: BTreeMap<String, usize>,
}

impl BatchTransposeReport {
    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0100_0000_01b3;
        for ev in &self.kept_events {
            for b in ev.id.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            for b in ev.tick.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            hash ^= u64::from(ev.channel);
            hash = hash.wrapping_mul(prime);
            hash ^= u64::from(ev.note);
            hash = hash.wrapping_mul(prime);
            hash ^= u64::from(ev.velocity);
            hash = hash.wrapping_mul(prime);
        }
        for id in &self.dropped_ids {
            for b in id.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
        }
        hash
    }
}

pub fn clamp_note_to_window(raw_note: i32, window: PitchWindow) -> (u8, bool) {
    let low = i32::from(window.low());
    let high = i32::from(window.high());
    if raw_note < low {
        (window.low(), true)
    } else if raw_note > high {
        (window.high(), true)
    } else {
        (raw_note as u8, false)
    }
}

fn select_narrow_fallback(
    raw_note: i32,
    window: PitchWindow,
    octave_step: u8,
    fallback: NarrowWindowFallback,
    anchor: Option<u8>,
) -> u8 {
    let low = i32::from(window.low());
    let high = i32::from(window.high());
    match fallback {
        NarrowWindowFallback::ClampLow => window.low(),
        NarrowWindowFallback::ClampHigh => window.high(),
        NarrowWindowFallback::ClampNearest => {
            if raw_note < low {
                window.low()
            } else {
                window.high()
            }
        }
        NarrowWindowFallback::AnchorOctaveShift => {
            let ref_note = match anchor {
                Some(a) => i32::from(a),
                None => low,
            };
            let step = i32::from(octave_step.max(1));
            let target_pc = raw_note.rem_euclid(step);
            let mut best = window.low();
            let mut best_dist = i32::MAX;
            let mut candidate = low;
            while candidate <= high {
                if candidate.rem_euclid(step) == target_pc {
                    let dist = (candidate - ref_note).abs();
                    if dist < best_dist {
                        best_dist = dist;
                        best = candidate as u8;
                    }
                }
                candidate += 1;
            }
            if best_dist == i32::MAX {
                if raw_note < low {
                    window.low()
                } else {
                    window.high()
                }
            } else {
                best
            }
        }
    }
}

pub fn fold_note_into_window(
    raw_note: i32,
    window: PitchWindow,
    octave_step: u8,
    fallback: NarrowWindowFallback,
    anchor: Option<u8>,
) -> Result<(u8, i32, bool), TransposeFoldError> {
    if octave_step == 0 || octave_step > 48 {
        return Err(TransposeFoldError::InvalidOctaveStep { step: octave_step });
    }
    let low = i32::from(window.low());
    let high = i32::from(window.high());
    let step = i32::from(octave_step);
    let mut current = raw_note;
    let mut shifts: i32 = 0;

    if current < low {
        let deficit = low - current;
        let k = (deficit + step - 1) / step;
        current = current.saturating_add(k.saturating_mul(step));
        shifts = shifts.saturating_add(k);
    } else if current > high {
        let excess = current - high;
        let k = (excess + step - 1) / step;
        current = current.saturating_sub(k.saturating_mul(step));
        shifts = shifts.saturating_sub(k);
    }

    if current >= low && current <= high {
        return Ok((current as u8, shifts, false));
    }

    let clamped = select_narrow_fallback(raw_note, window, octave_step, fallback, anchor);
    Ok((clamped, shifts, true))
}

pub fn reflect_note_into_window(raw_note: i32, window: PitchWindow) -> (u8, u32) {
    let low = i32::from(window.low());
    let high = i32::from(window.high());
    let span = high - low;
    if span == 0 {
        return (window.low(), u32::from(raw_note != low));
    }
    if raw_note >= low && raw_note <= high {
        return (raw_note as u8, 0);
    }
    let mut pos = raw_note - low;
    let mut bounces: u32 = 0;
    let period = span * 2;
    let mut wrapped = pos.rem_euclid(period);
    if pos < 0 {
        let cycles = ((-pos) + span - 1) / span;
        bounces = cycles.max(1) as u32;
    } else if pos > span {
        let cycles = (pos - 1) / span;
        bounces = cycles.max(1) as u32;
    }
    if wrapped > span {
        wrapped = period - wrapped;
    }
    pos = low + wrapped;
    (pos as u8, bounces)
}

pub fn snap_note_to_scale_in_window(
    note: u8,
    mask: u16,
    window: PitchWindow,
) -> Result<u8, TransposeFoldError> {
    let valid_bits = mask & 0x0FFF;
    if valid_bits == 0 || (mask & !0x0FFF) != 0 {
        return Err(TransposeFoldError::InvalidScaleMask { mask });
    }
    let low = i32::from(window.low());
    let high = i32::from(window.high());
    let target = i32::from(note);
    let mut best = note;
    let mut best_dist = i32::MAX;
    let mut candidate = low;
    while candidate <= high {
        let pc = candidate.rem_euclid(12);
        if (valid_bits & (1u16 << pc)) != 0 {
            let dist = (candidate - target).abs();
            if dist < best_dist || (dist == best_dist && candidate < i32::from(best)) {
                best_dist = dist;
                best = candidate as u8;
            }
        }
        candidate += 1;
    }
    if best_dist == i32::MAX {
        return Err(TransposeFoldError::PitchRangeTooNarrow {
            width: window.width(),
            min_width: 12,
        });
    }
    Ok(best)
}

pub fn apply_transpose_fold_note(
    source_note: u8,
    policy: &TransposeFoldPolicy,
) -> Result<MappedNoteResult, TransposeFoldError> {
    policy.validate()?;
    if source_note > 127 {
        return Err(TransposeFoldError::InvalidMidiNote {
            note: i32::from(source_note),
        });
    }
    let raw_target = i32::from(source_note).saturating_add(policy.semitones);
    let step = i32::from(policy.octave_step);
    let target_pc = raw_target.rem_euclid(step);

    if policy.window.contains(raw_target) {
        let base_note = raw_target as u8;
        let (final_note, resolution) = match policy.pitch_class_mode {
            PitchClassPreservation::Exact => (base_note, BoundaryResolution::InRange),
            PitchClassPreservation::NearestInScale { mask } => {
                let snapped = snap_note_to_scale_in_window(base_note, mask, policy.window)?;
                if snapped == base_note {
                    (snapped, BoundaryResolution::InRange)
                } else {
                    (
                        snapped,
                        BoundaryResolution::ScaleAdjusted {
                            pre_snap_note: base_note,
                        },
                    )
                }
            }
        };
        let preserved = i32::from(final_note).rem_euclid(step) == target_pc;
        return Ok(MappedNoteResult {
            source_note,
            raw_target,
            mapped_note: Some(final_note),
            resolution,
            pitch_class_preserved: preserved,
            delta_from_raw: i32::from(final_note) - raw_target,
        });
    }

    let (base_note, base_res) = match policy.boundary_mode {
        FoldBoundaryMode::HardClamp => {
            let (clamped, _) = clamp_note_to_window(raw_target, policy.window);
            (
                clamped,
                BoundaryResolution::HardClamped {
                    clamped_to: clamped,
                },
            )
        }
        FoldBoundaryMode::OctaveFold => {
            let (folded, shifts, fell_back) = fold_note_into_window(
                raw_target,
                policy.window,
                policy.octave_step,
                policy.narrow_fallback,
                policy.anchor_note,
            )?;
            if fell_back {
                return Err(TransposeFoldError::PitchRangeTooNarrow {
                    width: policy.window.width(),
                    min_width: policy.octave_step,
                });
            }
            (
                folded,
                BoundaryResolution::OctaveFolded {
                    octaves_shifted: shifts,
                },
            )
        }
        FoldBoundaryMode::FoldThenClamp => {
            let (folded, shifts, fell_back) = fold_note_into_window(
                raw_target,
                policy.window,
                policy.octave_step,
                policy.narrow_fallback,
                policy.anchor_note,
            )?;
            if fell_back {
                (
                    folded,
                    BoundaryResolution::FoldThenClamped {
                        octaves_shifted: shifts,
                        clamped_to: folded,
                    },
                )
            } else {
                (
                    folded,
                    BoundaryResolution::OctaveFolded {
                        octaves_shifted: shifts,
                    },
                )
            }
        }
        FoldBoundaryMode::ReflectBounce => {
            let (reflected, bounces) = reflect_note_into_window(raw_target, policy.window);
            (reflected, BoundaryResolution::Reflected { bounces })
        }
        FoldBoundaryMode::DropOutOfRange => {
            return Ok(MappedNoteResult {
                source_note,
                raw_target,
                mapped_note: None,
                resolution: BoundaryResolution::Dropped,
                pitch_class_preserved: false,
                delta_from_raw: 0,
            });
        }
        FoldBoundaryMode::StrictError => {
            return Err(TransposeFoldError::UnmappedPitchDropped {
                source_note,
                raw_target,
            });
        }
    };

    let (final_note, final_res) = match policy.pitch_class_mode {
        PitchClassPreservation::Exact => (base_note, base_res),
        PitchClassPreservation::NearestInScale { mask } => {
            let snapped = snap_note_to_scale_in_window(base_note, mask, policy.window)?;
            if snapped == base_note {
                (snapped, base_res)
            } else {
                (
                    snapped,
                    BoundaryResolution::ScaleAdjusted {
                        pre_snap_note: base_note,
                    },
                )
            }
        }
    };

    let preserved = i32::from(final_note).rem_euclid(step) == target_pc;
    Ok(MappedNoteResult {
        source_note,
        raw_target,
        mapped_note: Some(final_note),
        resolution: final_res,
        pitch_class_preserved: preserved,
        delta_from_raw: i32::from(final_note) - raw_target,
    })
}

fn resolution_label(res: BoundaryResolution) -> &'static str {
    match res {
        BoundaryResolution::InRange => "域内直通",
        BoundaryResolution::OctaveFolded { .. } => "八度折叠",
        BoundaryResolution::HardClamped { .. } => "硬钳位",
        BoundaryResolution::Reflected { .. } => "镜像反射",
        BoundaryResolution::FoldThenClamped { .. } => "折叠后钳位",
        BoundaryResolution::ScaleAdjusted { .. } => "音阶对齐",
        BoundaryResolution::Dropped => "越界丢弃",
    }
}

pub fn map_note_batch(
    events: &[MidiNoteEvent],
    policy: &TransposeFoldPolicy,
    max_batch: usize,
) -> Result<BatchTransposeReport, TransposeFoldError> {
    policy.validate()?;
    if events.len() > max_batch {
        return Err(TransposeFoldError::BatchLimitExceeded {
            count: events.len(),
            max: max_batch,
        });
    }

    let mut kept_events: Vec<MidiNoteEvent> = Vec::new();
    let mut dropped_ids = BTreeSet::new();
    let mut in_range_count = 0usize;
    let mut folded_count = 0usize;
    let mut clamped_count = 0usize;
    let mut reflected_count = 0usize;
    let mut scale_adjusted_count = 0usize;
    let mut collision_count = 0usize;
    let mut histogram_by_note: BTreeMap<u8, usize> = BTreeMap::new();
    let mut resolution_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut occupied: BTreeMap<(u64, u8, u8), usize> = BTreeMap::new();

    for ev in events {
        ev.validate()?;
        let res = apply_transpose_fold_note(ev.note, policy)?;
        let label = resolution_label(res.resolution).to_string();
        *resolution_counts.entry(label).or_insert(0) += 1;

        match res.resolution {
            BoundaryResolution::InRange => in_range_count += 1,
            BoundaryResolution::OctaveFolded { .. } => folded_count += 1,
            BoundaryResolution::HardClamped { .. } => clamped_count += 1,
            BoundaryResolution::Reflected { .. } => reflected_count += 1,
            BoundaryResolution::FoldThenClamped { .. } => {
                folded_count += 1;
                clamped_count += 1;
            }
            BoundaryResolution::ScaleAdjusted { .. } => scale_adjusted_count += 1,
            BoundaryResolution::Dropped => {}
        }

        if let Some(mapped) = res.mapped_note {
            let slot = (ev.tick, ev.channel, mapped);
            if let Some(idx) = occupied.get(&slot).copied() {
                collision_count += 1;
                if policy.deduplicate_collisions {
                    if ev.velocity > kept_events[idx].velocity {
                        dropped_ids.insert(kept_events[idx].id);
                        let mut updated = *ev;
                        updated.note = mapped;
                        kept_events[idx] = updated;
                    } else {
                        dropped_ids.insert(ev.id);
                    }
                    continue;
                }
            } else {
                occupied.insert(slot, kept_events.len());
            }

            let mut updated = *ev;
            updated.note = mapped;
            kept_events.push(updated);
            *histogram_by_note.entry(mapped).or_insert(0) += 1;
        } else {
            dropped_ids.insert(ev.id);
        }
    }

    Ok(BatchTransposeReport {
        kept_events,
        dropped_ids,
        in_range_count,
        folded_count,
        clamped_count,
        reflected_count,
        scale_adjusted_count,
        collision_count,
        histogram_by_note,
        resolution_counts,
    })
}

#[derive(Debug, Clone, Default)]
pub struct TransposeRuleRegistry {
    rules: BTreeMap<String, TransposeFoldPolicy>,
    locked_keys: BTreeSet<String>,
}

impl TransposeRuleRegistry {
    pub fn new() -> Self {
        Self {
            rules: BTreeMap::new(),
            locked_keys: BTreeSet::new(),
        }
    }

    pub fn register(
        &mut self,
        key: String,
        policy: TransposeFoldPolicy,
    ) -> Result<(), TransposeFoldError> {
        if key.trim().is_empty() {
            return Err(TransposeFoldError::InvalidRuleKey);
        }
        policy.validate()?;
        if self.rules.contains_key(&key) {
            return Err(TransposeFoldError::DuplicateRuleKey { key });
        }
        self.rules.insert(key, policy);
        Ok(())
    }

    pub fn lock(&mut self, key: &str) -> Result<(), TransposeFoldError> {
        if !self.rules.contains_key(key) {
            return Err(TransposeFoldError::RuleNotFound {
                key: key.to_string(),
            });
        }
        self.locked_keys.insert(key.to_string());
        Ok(())
    }

    pub fn unlock(&mut self, key: &str) -> Result<(), TransposeFoldError> {
        if !self.rules.contains_key(key) {
            return Err(TransposeFoldError::RuleNotFound {
                key: key.to_string(),
            });
        }
        self.locked_keys.remove(key);
        Ok(())
    }

    pub fn remove(&mut self, key: &str) -> Result<TransposeFoldPolicy, TransposeFoldError> {
        if self.locked_keys.contains(key) {
            return Err(TransposeFoldError::RuleLocked {
                key: key.to_string(),
            });
        }
        self.rules
            .remove(key)
            .ok_or_else(|| TransposeFoldError::RuleNotFound {
                key: key.to_string(),
            })
    }

    pub fn get(&self, key: &str) -> Result<&TransposeFoldPolicy, TransposeFoldError> {
        self.rules
            .get(key)
            .ok_or_else(|| TransposeFoldError::RuleNotFound {
                key: key.to_string(),
            })
    }

    pub fn apply_named(
        &self,
        key: &str,
        source_note: u8,
    ) -> Result<MappedNoteResult, TransposeFoldError> {
        if self.rules.is_empty() {
            return Err(TransposeFoldError::EmptyRuleSet);
        }
        let policy = self.get(key)?;
        apply_transpose_fold_note(source_note, policy)
    }

    pub fn list_keys(&self) -> Vec<String> {
        self.rules.keys().cloned().collect()
    }

    pub fn export_summary_map(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for (key, policy) in &self.rules {
            let locked = if self.locked_keys.contains(key) {
                "锁定"
            } else {
                "可编辑"
            };
            let val = format!(
                "半音={},窗=[{},{}],模式={:?},状态={}",
                policy.semitones,
                policy.window.low(),
                policy.window.high(),
                policy.boundary_mode,
                locked
            );
            out.insert(key.clone(), val);
        }
        out
    }
}

#[cfg(test)]
mod tests;
