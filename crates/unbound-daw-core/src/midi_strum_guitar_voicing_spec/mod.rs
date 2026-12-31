use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const PPQ: u64 = 960;
const MAX_VOICING_STRINGS: usize = 12;
const MAX_STRUM_SPREAD_TICKS: u64 = 960;
const MAX_PICK_PATTERN_STEPS: usize = 64;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MAX_VELOCITY_BIAS: i8 = 32;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MAX_BPS: u32 = 10_000;
const MAX_ACCEL_BPS: i32 = 8_000;
const MAX_HUMANIZE_TICKS: u16 = 48;
const MAX_HUMANIZE_VELOCITY: u8 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrumVoicingError {
    EmptyVoicing,
    TooManyStrings { count: usize, max: usize },
    DuplicateStringIndex { string_index: u8 },
    NoteOutOfRange { midi_note: u8 },
    VelocityBiasOutOfRange { bias: i8 },
    DurationZero,
    InvalidVelocity { velocity: u8 },
    VelocityBoundsInvalid { floor: u8, ceil: u8 },
    SpreadOutOfRange { spread_ticks: u64, max_ticks: u64 },
    DecayOutOfRange { field: &'static str, value_bps: u32 },
    AccelerationOutOfRange { accel_bps: i32 },
    HumanizeTicksOutOfRange { ticks: u16 },
    HumanizeVelocityOutOfRange { velocity: u8 },
    EmptyPickPattern,
    PickPatternTooLong { count: usize, max: usize },
    BpmOutOfRange { bpm_milli: u32 },
    IndexOutOfRange { index: usize, len: usize },
    ArithmeticOverflow,
}

impl fmt::Display for StrumVoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyVoicing => write!(f, "和弦指法音符列表不能为空"),
            Self::TooManyStrings { count, max } => {
                write!(f, "和弦声部数量 {count} 超过上限 {max}")
            }
            Self::DuplicateStringIndex { string_index } => {
                write!(f, "琴弦编号 {string_index} 重复")
            }
            Self::NoteOutOfRange { midi_note } => {
                write!(f, "音符编号 {midi_note} 超出 MIDI 有效范围 0..=127")
            }
            Self::VelocityBiasOutOfRange { bias } => {
                write!(f, "单弦力度偏置 {bias} 超出有效范围 -32..=32")
            }
            Self::DurationZero => write!(f, "音符时值必须大于 0 ticks"),
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值 {velocity} 超出有效范围 1..=127")
            }
            Self::VelocityBoundsInvalid { floor, ceil } => {
                write!(f, "力度下限 {floor} 不能高于上限 {ceil}")
            }
            Self::SpreadOutOfRange {
                spread_ticks,
                max_ticks,
            } => write!(
                f,
                "扫弦展宽 {spread_ticks} ticks 超过上限 {max_ticks} ticks"
            ),
            Self::DecayOutOfRange { field, value_bps } => {
                write!(f, "参数 {field} 万分比 {value_bps} 超出有效范围 0..=10000")
            }
            Self::AccelerationOutOfRange { accel_bps } => {
                write!(f, "扫弦加速度万分比 {accel_bps} 超出有效范围 -8000..=8000")
            }
            Self::HumanizeTicksOutOfRange { ticks } => {
                write!(
                    f,
                    "人性化时序抖动 {ticks} ticks 超过上限 {MAX_HUMANIZE_TICKS}"
                )
            }
            Self::HumanizeVelocityOutOfRange { velocity } => {
                write!(
                    f,
                    "人性化力度抖动 {velocity} 超过上限 {MAX_HUMANIZE_VELOCITY}"
                )
            }
            Self::EmptyPickPattern => write!(f, "交替拨弦序列不能为空"),
            Self::PickPatternTooLong { count, max } => {
                write!(f, "交替拨弦序列步数 {count} 超过上限 {max}")
            }
            Self::BpmOutOfRange { bpm_milli } => {
                write!(
                    f,
                    "速度值 {bpm_milli} 毫拍/分超出有效范围 {MIN_BPM_MILLI}..={MAX_BPM_MILLI}"
                )
            }
            Self::IndexOutOfRange { index, len } => {
                write!(f, "阶梯索引 {index} 超出长度 {len}")
            }
            Self::ArithmeticOverflow => write!(f, "整数运算发生溢出"),
        }
    }
}

impl Error for StrumVoicingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDirection {
    Down,
    Up,
    CenterOut,
    EdgesIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumCurveShape {
    Linear,
    Accelerating,
    Decelerating,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickStroke {
    Down,
    Up,
    Thumb,
    Ghost,
    PalmMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuitarStringNote {
    pub string_index: u8,
    pub midi_note: u8,
    pub velocity_bias: i8,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuitarVoicing {
    pub strings: Vec<GuitarStringNote>,
}

impl GuitarVoicing {
    pub fn new(strings: Vec<GuitarStringNote>) -> Result<Self, StrumVoicingError> {
        let voicing = Self { strings };
        voicing.validate()?;
        Ok(voicing)
    }

    pub fn validate(&self) -> Result<(), StrumVoicingError> {
        if self.strings.is_empty() {
            return Err(StrumVoicingError::EmptyVoicing);
        }
        if self.strings.len() > MAX_VOICING_STRINGS {
            return Err(StrumVoicingError::TooManyStrings {
                count: self.strings.len(),
                max: MAX_VOICING_STRINGS,
            });
        }
        let mut seen = BTreeSet::new();
        for note in &self.strings {
            if !seen.insert(note.string_index) {
                return Err(StrumVoicingError::DuplicateStringIndex {
                    string_index: note.string_index,
                });
            }
            if note.midi_note > MAX_MIDI_NOTE {
                return Err(StrumVoicingError::NoteOutOfRange {
                    midi_note: note.midi_note,
                });
            }
            if note.velocity_bias < -MAX_VELOCITY_BIAS || note.velocity_bias > MAX_VELOCITY_BIAS {
                return Err(StrumVoicingError::VelocityBiasOutOfRange {
                    bias: note.velocity_bias,
                });
            }
        }
        Ok(())
    }

    pub fn pitch_span_semitones(&self) -> u8 {
        let mut min_note = MAX_MIDI_NOTE;
        let mut max_note = 0_u8;
        for note in &self.strings {
            min_note = min_note.min(note.midi_note);
            max_note = max_note.max(note.midi_note);
        }
        max_note.saturating_sub(min_note)
    }

    pub fn ordered_indices(&self, direction: StrumDirection) -> Vec<usize> {
        let mut ascending: Vec<usize> = (0..self.strings.len()).collect();
        ascending.sort_by_key(|&idx| (self.strings[idx].string_index, self.strings[idx].midi_note));
        match direction {
            StrumDirection::Down => ascending,
            StrumDirection::Up => {
                ascending.reverse();
                ascending
            }
            StrumDirection::CenterOut => {
                let len = ascending.len();
                let mut out = Vec::with_capacity(len);
                let mut left = len / 2;
                let mut right = left;
                if len % 2 == 1 {
                    out.push(ascending[left]);
                    if left > 0 {
                        left -= 1;
                    }
                    right += 1;
                } else if left > 0 {
                    left -= 1;
                }
                while out.len() < len {
                    if right < len {
                        out.push(ascending[right]);
                        right += 1;
                    }
                    if out.len() < len {
                        out.push(ascending[left]);
                        left = left.saturating_sub(1);
                    }
                }
                out
            }
            StrumDirection::EdgesIn => {
                let len = ascending.len();
                let mut out = Vec::with_capacity(len);
                let mut left = 0_usize;
                let mut right = len.saturating_sub(1);
                while left <= right && out.len() < len {
                    out.push(ascending[left]);
                    if left < right {
                        out.push(ascending[right]);
                    }
                    left += 1;
                    if right == 0 {
                        break;
                    }
                    right -= 1;
                }
                out
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumTimingSpec {
    pub spread_ticks: u64,
    pub direction: StrumDirection,
    pub curve: StrumCurveShape,
    pub accel_bps: i32,
    pub humanize_ticks_max: u16,
    pub humanize_velocity_max: u8,
    pub deterministic_seed: u64,
}

impl StrumTimingSpec {
    pub fn validate(&self) -> Result<(), StrumVoicingError> {
        if self.spread_ticks > MAX_STRUM_SPREAD_TICKS {
            return Err(StrumVoicingError::SpreadOutOfRange {
                spread_ticks: self.spread_ticks,
                max_ticks: MAX_STRUM_SPREAD_TICKS,
            });
        }
        if self.accel_bps < -MAX_ACCEL_BPS || self.accel_bps > MAX_ACCEL_BPS {
            return Err(StrumVoicingError::AccelerationOutOfRange {
                accel_bps: self.accel_bps,
            });
        }
        if self.humanize_ticks_max > MAX_HUMANIZE_TICKS {
            return Err(StrumVoicingError::HumanizeTicksOutOfRange {
                ticks: self.humanize_ticks_max,
            });
        }
        if self.humanize_velocity_max > MAX_HUMANIZE_VELOCITY {
            return Err(StrumVoicingError::HumanizeVelocityOutOfRange {
                velocity: self.humanize_velocity_max,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlternatePickingSpec {
    pub base_velocity: u8,
    pub upstroke_decay_bps: u32,
    pub per_string_decay_bps: u32,
    pub ghost_velocity_scale_bps: u32,
    pub palm_mute_decay_bps: u32,
    pub accent_boost_bps: u32,
    pub floor_velocity: u8,
    pub ceil_velocity: u8,
}

impl AlternatePickingSpec {
    pub fn validate(&self) -> Result<(), StrumVoicingError> {
        if self.base_velocity < MIN_VELOCITY || self.base_velocity > MAX_VELOCITY {
            return Err(StrumVoicingError::InvalidVelocity {
                velocity: self.base_velocity,
            });
        }
        if self.floor_velocity < MIN_VELOCITY || self.floor_velocity > MAX_VELOCITY {
            return Err(StrumVoicingError::InvalidVelocity {
                velocity: self.floor_velocity,
            });
        }
        if self.ceil_velocity < MIN_VELOCITY || self.ceil_velocity > MAX_VELOCITY {
            return Err(StrumVoicingError::InvalidVelocity {
                velocity: self.ceil_velocity,
            });
        }
        if self.floor_velocity > self.ceil_velocity {
            return Err(StrumVoicingError::VelocityBoundsInvalid {
                floor: self.floor_velocity,
                ceil: self.ceil_velocity,
            });
        }
        let checks = [
            ("upstroke_decay_bps", self.upstroke_decay_bps),
            ("per_string_decay_bps", self.per_string_decay_bps),
            ("ghost_velocity_scale_bps", self.ghost_velocity_scale_bps),
            ("palm_mute_decay_bps", self.palm_mute_decay_bps),
            ("accent_boost_bps", self.accent_boost_bps),
        ];
        for (field, value_bps) in checks {
            if value_bps > MAX_BPS {
                return Err(StrumVoicingError::DecayOutOfRange { field, value_bps });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumPatternStep {
    pub offset_ticks: u64,
    pub duration_ticks: u64,
    pub stroke: PickStroke,
    pub accented: bool,
    pub spread_override_ticks: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrummedNoteEvent {
    pub string_index: u8,
    pub order_index: u8,
    pub midi_note: u8,
    pub onset_tick: u64,
    pub delay_ticks: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub stroke: PickStroke,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumLedgerSummary {
    pub event_count: usize,
    pub total_spread_ticks: u64,
    pub min_delay_ticks: u64,
    pub max_delay_ticks: u64,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub avg_velocity_milli: u32,
    pub muted_count: usize,
}

pub fn ppq_baseline() -> u64 {
    PPQ
}

pub fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn ticks_to_micros(ticks: u64, bpm_milli: u32) -> Result<u64, StrumVoicingError> {
    if bpm_milli < MIN_BPM_MILLI || bpm_milli > MAX_BPM_MILLI {
        return Err(StrumVoicingError::BpmOutOfRange { bpm_milli });
    }
    let numerator = u128::from(ticks)
        .checked_mul(60_000_000_000_u128)
        .ok_or(StrumVoicingError::ArithmeticOverflow)?;
    let denominator = u128::from(PPQ)
        .checked_mul(u128::from(bpm_milli))
        .ok_or(StrumVoicingError::ArithmeticOverflow)?;
    let rounded = numerator
        .checked_add(denominator / 2)
        .ok_or(StrumVoicingError::ArithmeticOverflow)?
        / denominator;
    u64::try_from(rounded).map_err(|_| StrumVoicingError::ArithmeticOverflow)
}

pub fn normalize_curve_position_bps(
    step_idx: usize,
    step_count: usize,
    curve: StrumCurveShape,
    accel_bps: i32,
) -> Result<u32, StrumVoicingError> {
    if accel_bps < -MAX_ACCEL_BPS || accel_bps > MAX_ACCEL_BPS {
        return Err(StrumVoicingError::AccelerationOutOfRange { accel_bps });
    }
    if step_idx >= step_count {
        return Err(StrumVoicingError::IndexOutOfRange {
            index: step_idx,
            len: step_count,
        });
    }
    if step_count <= 1 {
        return Ok(0);
    }
    let max_idx = (step_count - 1) as u128;
    let linear_bps = (step_idx as u128 * u128::from(MAX_BPS) + max_idx / 2) / max_idx;
    let max_bps_u128 = u128::from(MAX_BPS);
    let curved = match curve {
        StrumCurveShape::Linear => linear_bps,
        StrumCurveShape::Accelerating => {
            (linear_bps * linear_bps + max_bps_u128 / 2) / max_bps_u128
        }
        StrumCurveShape::Decelerating => {
            let inv = max_bps_u128.saturating_sub(linear_bps);
            max_bps_u128.saturating_sub((inv * inv + max_bps_u128 / 2) / max_bps_u128)
        }
        StrumCurveShape::SCurve => {
            let sq = linear_bps * linear_bps;
            let num = sq * (3 * max_bps_u128 - 2 * linear_bps);
            let den = max_bps_u128 * max_bps_u128;
            (num + den / 2) / den
        }
    };
    let accel_weight = accel_bps.unsigned_abs() as u128;
    let bent = if accel_bps > 0 {
        let accel_pos = (linear_bps * linear_bps + max_bps_u128 / 2) / max_bps_u128;
        ((curved * (max_bps_u128 - accel_weight)) + accel_pos * accel_weight + max_bps_u128 / 2)
            / max_bps_u128
    } else if accel_bps < 0 {
        let inv = max_bps_u128.saturating_sub(linear_bps);
        let decel_pos = max_bps_u128.saturating_sub((inv * inv + max_bps_u128 / 2) / max_bps_u128);
        ((curved * (max_bps_u128 - accel_weight)) + decel_pos * accel_weight + max_bps_u128 / 2)
            / max_bps_u128
    } else {
        curved
    };
    Ok(bent.min(max_bps_u128) as u32)
}

pub fn compute_strum_delay_ticks(
    step_idx: usize,
    step_count: usize,
    spec: &StrumTimingSpec,
) -> Result<u64, StrumVoicingError> {
    spec.validate()?;
    let pos_bps = normalize_curve_position_bps(step_idx, step_count, spec.curve, spec.accel_bps)?;
    let num = u128::from(spec.spread_ticks) * u128::from(pos_bps);
    let delay = (num + u128::from(MAX_BPS) / 2) / u128::from(MAX_BPS);
    Ok(delay.min(u128::from(MAX_STRUM_SPREAD_TICKS)) as u64)
}

pub fn compute_picked_velocity(
    stroke: PickStroke,
    order_index: usize,
    velocity_bias: i8,
    accented: bool,
    spec: &AlternatePickingSpec,
) -> Result<u8, StrumVoicingError> {
    spec.validate()?;
    if velocity_bias < -MAX_VELOCITY_BIAS || velocity_bias > MAX_VELOCITY_BIAS {
        return Err(StrumVoicingError::VelocityBiasOutOfRange {
            bias: velocity_bias,
        });
    }
    let mut scaled = u128::from(spec.base_velocity) * u128::from(MAX_BPS);
    let max_bps_u128 = u128::from(MAX_BPS);
    let stroke_factor = match stroke {
        PickStroke::Down => max_bps_u128,
        PickStroke::Up => max_bps_u128.saturating_sub(u128::from(spec.upstroke_decay_bps)),
        PickStroke::Thumb => max_bps_u128.saturating_sub(u128::from(spec.upstroke_decay_bps) / 2),
        PickStroke::Ghost => u128::from(spec.ghost_velocity_scale_bps),
        PickStroke::PalmMute => max_bps_u128.saturating_sub(u128::from(spec.palm_mute_decay_bps)),
    };
    scaled = (scaled * stroke_factor + max_bps_u128 / 2) / max_bps_u128;
    let step_retention = max_bps_u128.saturating_sub(u128::from(spec.per_string_decay_bps));
    for _ in 0..order_index {
        scaled = (scaled * step_retention + max_bps_u128 / 2) / max_bps_u128;
    }
    if accented {
        let boost = max_bps_u128 + u128::from(spec.accent_boost_bps);
        scaled = (scaled * boost + max_bps_u128 / 2) / max_bps_u128;
    }
    let raw_vel = ((scaled + max_bps_u128 / 2) / max_bps_u128) as i64 + i64::from(velocity_bias);
    let clamped = raw_vel.clamp(
        i64::from(spec.floor_velocity),
        i64::from(spec.ceil_velocity),
    );
    Ok(clamped as u8)
}

fn humanize_signed(seed: u64, tag_a: u64, tag_b: u64, limit: u64) -> i64 {
    if limit == 0 {
        return 0;
    }
    let mut state = seed ^ tag_a.wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ tag_b;
    let r = splitmix64_next(&mut state);
    let span = limit.saturating_mul(2).saturating_add(1);
    (r % span) as i64 - limit as i64
}

pub fn render_strum_chord(
    voicing: &GuitarVoicing,
    base_onset_tick: u64,
    duration_ticks: u64,
    stroke: PickStroke,
    accented: bool,
    timing: &StrumTimingSpec,
    picking: &AlternatePickingSpec,
) -> Result<Vec<StrummedNoteEvent>, StrumVoicingError> {
    voicing.validate()?;
    timing.validate()?;
    picking.validate()?;
    if duration_ticks == 0 {
        return Err(StrumVoicingError::DurationZero);
    }
    let ordered = voicing.ordered_indices(timing.direction);
    let count = ordered.len();
    let mut events = Vec::with_capacity(count);
    for (order_index, &src_idx) in ordered.iter().enumerate() {
        let note = voicing.strings[src_idx];
        let base_delay = compute_strum_delay_ticks(order_index, count, timing)?;
        let jitter_tick = humanize_signed(
            timing.deterministic_seed,
            base_onset_tick.wrapping_add(u64::from(note.string_index)),
            order_index as u64,
            u64::from(timing.humanize_ticks_max),
        );
        let onset_signed = base_onset_tick as i128 + base_delay as i128 + jitter_tick as i128;
        let onset_tick = onset_signed.max(0) as u64;
        let delay_ticks = onset_tick.saturating_sub(base_onset_tick);
        let effective_stroke = if note.muted {
            PickStroke::PalmMute
        } else {
            stroke
        };
        let base_vel = compute_picked_velocity(
            effective_stroke,
            order_index,
            note.velocity_bias,
            accented && !note.muted,
            picking,
        )?;
        let jitter_vel = humanize_signed(
            timing.deterministic_seed ^ 0xA24B_AED4_963E_E407,
            base_onset_tick.wrapping_add(u64::from(note.midi_note)),
            order_index as u64,
            u64::from(timing.humanize_velocity_max),
        );
        let vel = (i64::from(base_vel) + jitter_vel).clamp(
            i64::from(picking.floor_velocity),
            i64::from(picking.ceil_velocity),
        ) as u8;
        events.push(StrummedNoteEvent {
            string_index: note.string_index,
            order_index: order_index as u8,
            midi_note: note.midi_note,
            onset_tick,
            delay_ticks,
            duration_ticks,
            velocity: vel,
            stroke: effective_stroke,
            muted: note.muted,
        });
    }
    Ok(events)
}

pub fn render_alternate_pick_pattern(
    voicing: &GuitarVoicing,
    bar_start_tick: u64,
    pattern: &[StrumPatternStep],
    timing: &StrumTimingSpec,
    picking: &AlternatePickingSpec,
) -> Result<Vec<StrummedNoteEvent>, StrumVoicingError> {
    voicing.validate()?;
    timing.validate()?;
    picking.validate()?;
    if pattern.is_empty() {
        return Err(StrumVoicingError::EmptyPickPattern);
    }
    if pattern.len() > MAX_PICK_PATTERN_STEPS {
        return Err(StrumVoicingError::PickPatternTooLong {
            count: pattern.len(),
            max: MAX_PICK_PATTERN_STEPS,
        });
    }
    let mut all_events = Vec::new();
    for (step_idx, step) in pattern.iter().enumerate() {
        let mut step_timing = *timing;
        step_timing.direction = match step.stroke {
            PickStroke::Up => StrumDirection::Up,
            PickStroke::Down | PickStroke::Thumb | PickStroke::Ghost | PickStroke::PalmMute => {
                StrumDirection::Down
            }
        };
        if let Some(spread) = step.spread_override_ticks {
            step_timing.spread_ticks = spread;
        }
        step_timing.deterministic_seed = timing
            .deterministic_seed
            .wrapping_add((step_idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let onset = bar_start_tick
            .checked_add(step.offset_ticks)
            .ok_or(StrumVoicingError::ArithmeticOverflow)?;
        let mut step_events = render_strum_chord(
            voicing,
            onset,
            step.duration_ticks,
            step.stroke,
            step.accented,
            &step_timing,
            picking,
        )?;
        all_events.append(&mut step_events);
    }
    Ok(all_events)
}

pub fn summarize_strum_events(events: &[StrummedNoteEvent]) -> StrumLedgerSummary {
    if events.is_empty() {
        return StrumLedgerSummary {
            event_count: 0,
            total_spread_ticks: 0,
            min_delay_ticks: 0,
            max_delay_ticks: 0,
            min_velocity: 0,
            max_velocity: 0,
            avg_velocity_milli: 0,
            muted_count: 0,
        };
    }
    let mut min_delay = u64::MAX;
    let mut max_delay = 0_u64;
    let mut min_vel = u8::MAX;
    let mut max_vel = 0_u8;
    let mut sum_vel = 0_u128;
    let mut muted_count = 0_usize;
    for ev in events {
        min_delay = min_delay.min(ev.delay_ticks);
        max_delay = max_delay.max(ev.delay_ticks);
        min_vel = min_vel.min(ev.velocity);
        max_vel = max_vel.max(ev.velocity);
        sum_vel += u128::from(ev.velocity);
        if ev.muted {
            muted_count += 1;
        }
    }
    let count = events.len() as u128;
    let avg_velocity_milli = ((sum_vel * 1000 + count / 2) / count) as u32;
    StrumLedgerSummary {
        event_count: events.len(),
        total_spread_ticks: max_delay.saturating_sub(min_delay),
        min_delay_ticks: min_delay,
        max_delay_ticks: max_delay,
        min_velocity: min_vel,
        max_velocity: max_vel,
        avg_velocity_milli,
        muted_count,
    }
}

#[cfg(test)]
mod tests;
