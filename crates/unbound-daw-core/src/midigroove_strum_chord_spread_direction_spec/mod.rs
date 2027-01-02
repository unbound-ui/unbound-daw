use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResolvedDirection {
    Down,
    Up,
    OutsideIn,
    InsideOut,
    RandomSeeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDirection {
    Down,
    Up,
    AlternateDownFirst,
    AlternateUpFirst,
    OutsideIn,
    InsideOut,
    RandomSeeded { seed: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpreadCurve {
    Linear,
    Accelerando { power: f64 },
    Ritardando { power: f64 },
    SCurve,
    Exponential { tension: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailAlignMode {
    PreserveDuration,
    AlignToChordEnd,
    AlignToStrummedEnd,
    AlignToGridEnd { grid_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityRamp {
    None,
    Linear { start_scale: f64, end_scale: f64 },
    AccentFirst { first_scale: f64, rest_scale: f64 },
    AccentLast { rest_scale: f64, last_scale: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordNoteInput {
    pub note_id: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub channel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrumConfig {
    pub direction: StrumDirection,
    pub curve: SpreadCurve,
    pub total_spread_ticks: u64,
    pub tail_align: TailAlignMode,
    pub velocity_ramp: VelocityRamp,
    pub min_duration_ticks: u64,
    pub max_start_delta_ticks: u64,
    pub micro_jitter_ticks: u64,
    pub jitter_seed: u64,
    pub preserve_pitch_tie_order: bool,
}

impl StrumConfig {
    pub fn default_guitar_down(total_spread_ticks: u64) -> Self {
        Self {
            direction: StrumDirection::Down,
            curve: SpreadCurve::Linear,
            total_spread_ticks,
            tail_align: TailAlignMode::AlignToStrummedEnd,
            velocity_ramp: VelocityRamp::Linear {
                start_scale: 1.0,
                end_scale: 0.9,
            },
            min_duration_ticks: 1,
            max_start_delta_ticks: 15,
            micro_jitter_ticks: 0,
            jitter_seed: 0,
            preserve_pitch_tie_order: true,
        }
    }

    pub fn default_guitar_alternate(total_spread_ticks: u64) -> Self {
        Self {
            direction: StrumDirection::AlternateDownFirst,
            curve: SpreadCurve::Accelerando { power: 1.35 },
            total_spread_ticks,
            tail_align: TailAlignMode::AlignToChordEnd,
            velocity_ramp: VelocityRamp::AccentFirst {
                first_scale: 1.08,
                rest_scale: 0.94,
            },
            min_duration_ticks: 1,
            max_start_delta_ticks: 15,
            micro_jitter_ticks: 0,
            jitter_seed: 0,
            preserve_pitch_tie_order: true,
        }
    }

    pub fn default_harp_spread(total_spread_ticks: u64) -> Self {
        Self {
            direction: StrumDirection::Up,
            curve: SpreadCurve::SCurve,
            total_spread_ticks,
            tail_align: TailAlignMode::AlignToStrummedEnd,
            velocity_ramp: VelocityRamp::None,
            min_duration_ticks: 1,
            max_start_delta_ticks: 24,
            micro_jitter_ticks: 0,
            jitter_seed: 0,
            preserve_pitch_tie_order: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrummedNote {
    pub note_id: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub original_start_tick: u64,
    pub strummed_start_tick: u64,
    pub original_end_tick: u64,
    pub aligned_end_tick: u64,
    pub strum_order_index: usize,
    pub offset_ticks: u64,
    pub channel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumChordSummary {
    pub chord_index: usize,
    pub note_count: usize,
    pub resolved_direction: ResolvedDirection,
    pub chord_start_tick: u64,
    pub max_offset_ticks: u64,
    pub original_chord_end_tick: u64,
    pub aligned_chord_end_tick: u64,
    pub clamped_min_duration_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumPlanReport {
    pub notes: Vec<StrummedNote>,
    pub chords: Vec<StrumChordSummary>,
    pub by_note_id: BTreeMap<u64, StrummedNote>,
    pub touched_channels: BTreeSet<u8>,
    pub total_notes: usize,
    pub total_chords: usize,
    pub total_clamped_notes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrumSpecError {
    InvalidPitch { note_id: u64, pitch: u8 },
    InvalidVelocity { note_id: u64, velocity: u8 },
    InvalidChannel { note_id: u64, channel: u8 },
    ZeroDuration { note_id: u64 },
    DuplicateNoteId { note_id: u64 },
    InvalidCurveParameter { message: String },
    InvalidVelocityScale { message: String },
    InvalidMinDuration,
    InvalidGridTicks,
    OverflowError { context: String },
}

impl fmt::Display for StrumSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPitch { note_id, pitch } => {
                write!(f, "音符 {note_id} 的音高 {pitch} 超出范围 0..=127")
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(f, "音符 {note_id} 的力度 {velocity} 超出范围 1..=127")
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(f, "音符 {note_id} 的通道 {channel} 超出范围 0..=15")
            }
            Self::ZeroDuration { note_id } => {
                write!(f, "音符 {note_id} 的时值必须大于 0")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符编号 {note_id}")
            }
            Self::InvalidCurveParameter { message } => {
                write!(f, "扩散曲线参数非法：{message}")
            }
            Self::InvalidVelocityScale { message } => {
                write!(f, "力度缩放参数非法：{message}")
            }
            Self::InvalidMinDuration => {
                write!(f, "最小时值必须大于 0")
            }
            Self::InvalidGridTicks => {
                write!(f, "尾音网格对齐粒度必须大于 0")
            }
            Self::OverflowError { context } => {
                write!(f, "时间刻度计算溢出：{context}")
            }
        }
    }
}

impl std::error::Error for StrumSpecError {}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn validate_scale(scale: f64, label: &str) -> Result<(), StrumSpecError> {
    if !scale.is_finite() || !(0.0..=4.0).contains(&scale) {
        return Err(StrumSpecError::InvalidVelocityScale {
            message: format!("{label} 必须为 0.0 到 4.0 之间的有限数值"),
        });
    }
    Ok(())
}

pub fn validate_strum_config(config: &StrumConfig) -> Result<(), StrumSpecError> {
    if config.min_duration_ticks == 0 {
        return Err(StrumSpecError::InvalidMinDuration);
    }

    match config.tail_align {
        TailAlignMode::AlignToGridEnd { grid_ticks } if grid_ticks == 0 => {
            return Err(StrumSpecError::InvalidGridTicks);
        }
        _ => {}
    }

    match config.curve {
        SpreadCurve::Linear | SpreadCurve::SCurve => {}
        SpreadCurve::Accelerando { power } | SpreadCurve::Ritardando { power } => {
            if !power.is_finite() || !(1.0..=8.0).contains(&power) {
                return Err(StrumSpecError::InvalidCurveParameter {
                    message: String::from("幂指数必须在 1.0 到 8.0 之间且为有限数值"),
                });
            }
        }
        SpreadCurve::Exponential { tension } => {
            if !tension.is_finite() || !(-8.0..=8.0).contains(&tension) {
                return Err(StrumSpecError::InvalidCurveParameter {
                    message: String::from("指数张力系数必须在 -8.0 到 8.0 之间且为有限数值"),
                });
            }
        }
    }

    match config.velocity_ramp {
        VelocityRamp::None => {}
        VelocityRamp::Linear {
            start_scale,
            end_scale,
        } => {
            validate_scale(start_scale, "起始力度缩放")?;
            validate_scale(end_scale, "结束力度缩放")?;
        }
        VelocityRamp::AccentFirst {
            first_scale,
            rest_scale,
        } => {
            validate_scale(first_scale, "首音力度缩放")?;
            validate_scale(rest_scale, "其余音力度缩放")?;
        }
        VelocityRamp::AccentLast {
            rest_scale,
            last_scale,
        } => {
            validate_scale(rest_scale, "其余音力度缩放")?;
            validate_scale(last_scale, "尾音力度缩放")?;
        }
    }

    Ok(())
}

pub fn validate_chord_notes(notes: &[ChordNoteInput]) -> Result<(), StrumSpecError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if note.pitch > 127 {
            return Err(StrumSpecError::InvalidPitch {
                note_id: note.note_id,
                pitch: note.pitch,
            });
        }
        if note.velocity == 0 || note.velocity > 127 {
            return Err(StrumSpecError::InvalidVelocity {
                note_id: note.note_id,
                velocity: note.velocity,
            });
        }
        if note.channel > 15 {
            return Err(StrumSpecError::InvalidChannel {
                note_id: note.note_id,
                channel: note.channel,
            });
        }
        if note.duration_ticks == 0 {
            return Err(StrumSpecError::ZeroDuration {
                note_id: note.note_id,
            });
        }
        if !seen_ids.insert(note.note_id) {
            return Err(StrumSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        note.start_tick
            .checked_add(note.duration_ticks)
            .ok_or_else(|| StrumSpecError::OverflowError {
                context: format!("音符 {} 结束刻度溢出", note.note_id),
            })?;
    }
    Ok(())
}

pub fn evaluate_spread_curve(curve: SpreadCurve, t: f64) -> Result<f64, StrumSpecError> {
    if !t.is_finite() {
        return Err(StrumSpecError::InvalidCurveParameter {
            message: String::from("归一化位置必须为有限数值"),
        });
    }
    let clamped = t.clamp(0.0, 1.0);
    let value = match curve {
        SpreadCurve::Linear => clamped,
        SpreadCurve::Accelerando { power } => {
            if !power.is_finite() || !(1.0..=8.0).contains(&power) {
                return Err(StrumSpecError::InvalidCurveParameter {
                    message: String::from("加速幂指数必须在 1.0 到 8.0 之间"),
                });
            }
            clamped.powf(power)
        }
        SpreadCurve::Ritardando { power } => {
            if !power.is_finite() || !(1.0..=8.0).contains(&power) {
                return Err(StrumSpecError::InvalidCurveParameter {
                    message: String::from("渐慢幂指数必须在 1.0 到 8.0 之间"),
                });
            }
            1.0 - (1.0 - clamped).powf(power)
        }
        SpreadCurve::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
        SpreadCurve::Exponential { tension } => {
            if !tension.is_finite() || !(-8.0..=8.0).contains(&tension) {
                return Err(StrumSpecError::InvalidCurveParameter {
                    message: String::from("指数张力系数必须在 -8.0 到 8.0 之间"),
                });
            }
            if tension.abs() < 1e-6 {
                clamped
            } else {
                let denom = tension.exp() - 1.0;
                ((tension * clamped).exp() - 1.0) / denom
            }
        }
    };
    Ok(value.clamp(0.0, 1.0))
}

fn resolve_direction(direction: StrumDirection, chord_index: usize) -> ResolvedDirection {
    match direction {
        StrumDirection::Down => ResolvedDirection::Down,
        StrumDirection::Up => ResolvedDirection::Up,
        StrumDirection::AlternateDownFirst => {
            if chord_index % 2 == 0 {
                ResolvedDirection::Down
            } else {
                ResolvedDirection::Up
            }
        }
        StrumDirection::AlternateUpFirst => {
            if chord_index % 2 == 0 {
                ResolvedDirection::Up
            } else {
                ResolvedDirection::Down
            }
        }
        StrumDirection::OutsideIn => ResolvedDirection::OutsideIn,
        StrumDirection::InsideOut => ResolvedDirection::InsideOut,
        StrumDirection::RandomSeeded { .. } => ResolvedDirection::RandomSeeded,
    }
}

pub fn resolve_chord_order(
    group: &[ChordNoteInput],
    direction: StrumDirection,
    chord_index: usize,
    preserve_pitch_tie_order: bool,
) -> (ResolvedDirection, Vec<usize>) {
    let n = group.len();
    let mut base: Vec<usize> = (0..n).collect();
    base.sort_by(|&a, &b| {
        let cmp_pitch = group[a].pitch.cmp(&group[b].pitch);
        if cmp_pitch != core::cmp::Ordering::Equal {
            return cmp_pitch;
        }
        if preserve_pitch_tie_order {
            group[a].note_id.cmp(&group[b].note_id)
        } else {
            group[a].start_tick.cmp(&group[b].start_tick)
        }
    });

    let resolved = resolve_direction(direction, chord_index);
    let ordered = match resolved {
        ResolvedDirection::Down => base,
        ResolvedDirection::Up => {
            base.reverse();
            base
        }
        ResolvedDirection::OutsideIn => {
            let mut out = Vec::with_capacity(n);
            let mut left = 0usize;
            let mut right = n;
            while left < right {
                out.push(base[left]);
                left += 1;
                if left < right {
                    right -= 1;
                    out.push(base[right]);
                }
            }
            out
        }
        ResolvedDirection::InsideOut => {
            let mut out = Vec::with_capacity(n);
            if n > 0 {
                let mid = (n - 1) / 2;
                out.push(base[mid]);
                let mut step = 1usize;
                while out.len() < n {
                    if mid + step < n {
                        out.push(base[mid + step]);
                    }
                    if step <= mid && out.len() < n {
                        out.push(base[mid - step]);
                    }
                    step += 1;
                }
            }
            out
        }
        ResolvedDirection::RandomSeeded => {
            let seed = match direction {
                StrumDirection::RandomSeeded { seed } => seed,
                _ => 0,
            };
            let mut state =
                splitmix64(seed ^ (chord_index as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
            let mut i = n;
            while i > 1 {
                i -= 1;
                state = splitmix64(state);
                let j = (state as usize) % (i + 1);
                base.swap(i, j);
            }
            base
        }
    };

    (resolved, ordered)
}

fn scale_velocity(velocity: u8, ramp: VelocityRamp, order_idx: usize, count: usize) -> u8 {
    let scale = match ramp {
        VelocityRamp::None => 1.0,
        VelocityRamp::Linear {
            start_scale,
            end_scale,
        } => {
            if count <= 1 {
                start_scale
            } else {
                let t = (order_idx as f64) / ((count - 1) as f64);
                start_scale + (end_scale - start_scale) * t
            }
        }
        VelocityRamp::AccentFirst {
            first_scale,
            rest_scale,
        } => {
            if order_idx == 0 {
                first_scale
            } else {
                rest_scale
            }
        }
        VelocityRamp::AccentLast {
            rest_scale,
            last_scale,
        } => {
            if count > 0 && order_idx == count - 1 {
                last_scale
            } else {
                rest_scale
            }
        }
    };
    let scaled = ((velocity as f64) * scale).round();
    if scaled <= 1.0 {
        1
    } else if scaled >= 127.0 {
        127
    } else {
        scaled as u8
    }
}

fn compute_jitter(seed: u64, chord_index: usize, order_idx: usize, max_jitter: u64) -> i64 {
    if max_jitter == 0 || order_idx == 0 {
        return 0;
    }
    let mixed = splitmix64(
        seed ^ (chord_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (order_idx as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9),
    );
    let span = max_jitter.saturating_mul(2).saturating_add(1);
    let raw = mixed % span;
    (raw as i64) - (max_jitter as i64)
}

fn group_into_chords(
    notes: &[ChordNoteInput],
    max_start_delta_ticks: u64,
) -> Vec<Vec<ChordNoteInput>> {
    if notes.is_empty() {
        return Vec::new();
    }
    let mut sorted = notes.to_vec();
    sorted.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));

    let mut groups: Vec<Vec<ChordNoteInput>> = Vec::new();
    let mut current: Vec<ChordNoteInput> = vec![sorted[0]];
    let mut anchor = sorted[0].start_tick;

    for note in sorted.into_iter().skip(1) {
        let limit = anchor.saturating_add(max_start_delta_ticks);
        if note.start_tick <= limit {
            current.push(note);
        } else {
            groups.push(current);
            anchor = note.start_tick;
            current = vec![note];
        }
    }
    groups.push(current);
    groups
}

fn align_end_tick(
    strummed_start: u64,
    original_end: u64,
    original_chord_end: u64,
    strummed_chord_end: u64,
    tail_align: TailAlignMode,
    min_duration_ticks: u64,
) -> Result<(u64, bool), StrumSpecError> {
    let min_end = strummed_start
        .checked_add(min_duration_ticks)
        .ok_or_else(|| StrumSpecError::OverflowError {
            context: String::from("最小时值结束刻度溢出"),
        })?;
    let raw_target = match tail_align {
        TailAlignMode::PreserveDuration => {
            let duration = original_end.saturating_sub(strummed_start);
            if duration < min_duration_ticks {
                min_end
            } else {
                original_end
            }
        }
        TailAlignMode::AlignToChordEnd => original_chord_end,
        TailAlignMode::AlignToStrummedEnd => strummed_chord_end,
        TailAlignMode::AlignToGridEnd { grid_ticks } => {
            let base = strummed_chord_end.max(min_end);
            let rem = base % grid_ticks;
            if rem == 0 {
                base
            } else {
                base.checked_add(grid_ticks - rem)
                    .ok_or_else(|| StrumSpecError::OverflowError {
                        context: String::from("网格对齐结束刻度溢出"),
                    })?
            }
        }
    };

    if raw_target < min_end {
        Ok((min_end, true))
    } else {
        Ok((raw_target, false))
    }
}

pub fn compute_strum_plan(
    notes: &[ChordNoteInput],
    config: &StrumConfig,
) -> Result<StrumPlanReport, StrumSpecError> {
    validate_strum_config(config)?;
    validate_chord_notes(notes)?;

    let groups = group_into_chords(notes, config.max_start_delta_ticks);
    let mut output_notes = Vec::with_capacity(notes.len());
    let mut chord_summaries = Vec::with_capacity(groups.len());
    let mut by_note_id = BTreeMap::new();
    let mut touched_channels = BTreeSet::new();
    let mut total_clamped_notes = 0usize;

    for (chord_index, group) in groups.iter().enumerate() {
        let chord_start_tick = group.iter().map(|n| n.start_tick).min().unwrap_or(0);
        let original_chord_end_tick = group
            .iter()
            .map(|n| n.start_tick.saturating_add(n.duration_ticks))
            .max()
            .unwrap_or(chord_start_tick);

        let (resolved_direction, ordered_indices) = resolve_chord_order(
            group,
            config.direction,
            chord_index,
            config.preserve_pitch_tie_order,
        );

        let count = ordered_indices.len();
        let mut staged: Vec<(ChordNoteInput, usize, u64, u64, u64, u8)> = Vec::with_capacity(count);
        let mut max_offset_ticks = 0u64;
        let mut strummed_chord_end_tick = chord_start_tick;

        for (order_idx, &group_idx) in ordered_indices.iter().enumerate() {
            let note = group[group_idx];
            let base_offset = if count <= 1 {
                0u64
            } else {
                let t = (order_idx as f64) / ((count - 1) as f64);
                let ratio = evaluate_spread_curve(config.curve, t)?;
                ((config.total_spread_ticks as f64) * ratio).round() as u64
            };
            let jitter = compute_jitter(
                config.jitter_seed,
                chord_index,
                order_idx,
                config.micro_jitter_ticks,
            );
            let offset_ticks = if jitter >= 0 {
                base_offset
                    .saturating_add(jitter as u64)
                    .min(config.total_spread_ticks)
            } else {
                base_offset.saturating_sub((-jitter) as u64)
            };
            let strummed_start = chord_start_tick.checked_add(offset_ticks).ok_or_else(|| {
                StrumSpecError::OverflowError {
                    context: format!("音符 {} 扫弦起始刻度溢出", note.note_id),
                }
            })?;
            let original_end = note
                .start_tick
                .checked_add(note.duration_ticks)
                .ok_or_else(|| StrumSpecError::OverflowError {
                    context: format!("音符 {} 原始结束刻度溢出", note.note_id),
                })?;
            let preserved_end =
                strummed_start
                    .checked_add(note.duration_ticks)
                    .ok_or_else(|| StrumSpecError::OverflowError {
                        context: format!("音符 {} 保持时值结束刻度溢出", note.note_id),
                    })?;

            if offset_ticks > max_offset_ticks {
                max_offset_ticks = offset_ticks;
            }
            if preserved_end > strummed_chord_end_tick {
                strummed_chord_end_tick = preserved_end;
            }

            let new_velocity =
                scale_velocity(note.velocity, config.velocity_ramp, order_idx, count);
            staged.push((
                note,
                order_idx,
                offset_ticks,
                strummed_start,
                original_end,
                new_velocity,
            ));
        }

        let mut clamped_count = 0usize;
        let mut aligned_chord_end_tick = chord_start_tick;

        for (note, order_idx, offset_ticks, strummed_start, original_end, new_velocity) in staged {
            let preserve_target_end = match config.tail_align {
                TailAlignMode::PreserveDuration => strummed_start
                    .checked_add(note.duration_ticks)
                    .ok_or_else(|| StrumSpecError::OverflowError {
                        context: format!("音符 {} 保持尾音溢出", note.note_id),
                    })?,
                _ => original_end,
            };
            let (aligned_end, clamped) = align_end_tick(
                strummed_start,
                preserve_target_end,
                original_chord_end_tick,
                strummed_chord_end_tick,
                config.tail_align,
                config.min_duration_ticks,
            )?;
            if clamped {
                clamped_count += 1;
            }
            if aligned_end > aligned_chord_end_tick {
                aligned_chord_end_tick = aligned_end;
            }

            let record = StrummedNote {
                note_id: note.note_id,
                pitch: note.pitch,
                velocity: new_velocity,
                original_start_tick: note.start_tick,
                strummed_start_tick: strummed_start,
                original_end_tick: original_end,
                aligned_end_tick: aligned_end,
                strum_order_index: order_idx,
                offset_ticks,
                channel: note.channel,
            };
            touched_channels.insert(record.channel);
            by_note_id.insert(record.note_id, record);
            output_notes.push(record);
        }

        total_clamped_notes += clamped_count;
        chord_summaries.push(StrumChordSummary {
            chord_index,
            note_count: count,
            resolved_direction,
            chord_start_tick,
            max_offset_ticks,
            original_chord_end_tick,
            aligned_chord_end_tick,
            clamped_min_duration_count: clamped_count,
        });
    }

    let total_notes = output_notes.len();
    let total_chords = chord_summaries.len();
    Ok(StrumPlanReport {
        notes: output_notes,
        chords: chord_summaries,
        by_note_id,
        touched_channels,
        total_notes,
        total_chords,
        total_clamped_notes,
    })
}

pub fn compute_note_delta_histogram(report: &StrumPlanReport) -> BTreeMap<u64, usize> {
    let mut histogram = BTreeMap::new();
    for note in &report.notes {
        let entry = histogram.entry(note.offset_ticks).or_insert(0);
        *entry += 1;
    }
    histogram
}

#[cfg(test)]
mod tests;
