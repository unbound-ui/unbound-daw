use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_NOTE_ON_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const NOTE_OFF_VELOCITY: u8 = 0;
const MIN_RATIO_BPS: u32 = 100;
const UNIT_RATIO_BPS: u32 = 10_000;
const MAX_RATIO_BPS: u32 = 80_000;
const MAX_BLEND_BPS: u32 = 10_000;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MAKEUP_OFFSET: i16 = 126;
const MIN_MAKEUP_OFFSET: i16 = -126;
const DEFAULT_MAX_EVENTS: usize = 16_384;
const LUT_LEN: usize = 128;

pub fn default_min_note_on_velocity() -> u8 {
    MIN_NOTE_ON_VELOCITY
}

pub fn default_max_midi_velocity() -> u8 {
    MAX_MIDI_VELOCITY
}

pub fn unit_ratio_bps() -> u32 {
    UNIT_RATIO_BPS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VelocityRemapError {
    ZeroNoteOnVelocity { index: usize },
    VelocityOutOfRange { value: u8, min: u8, max: u8 },
    InvalidDeadzoneBounds { min_floor: u8, max_ceiling: u8 },
    InvalidCompressionWindow { low_input: u8, high_input: u8 },
    InvalidOutputRange { low_output: u8, high_output: u8 },
    InvalidRatioBps { ratio_bps: u32, min: u32, max: u32 },
    InvalidBlendBps { blend_bps: u32 },
    InvalidPivotVelocity { pivot: u8 },
    InvalidFixedTarget { target: u8 },
    InvalidMakeupOffset { offset: i16 },
    InvalidChannel { channel: u8 },
    EventBatchTooLarge { count: usize, max: usize },
    EmptyEventBatch,
    ZeroNoteOnDropDetected { note_id: u64 },
}

impl fmt::Display for VelocityRemapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroNoteOnVelocity { index } => {
                write!(
                    f,
                    "音符索引 {index} 的起音力度为 0，违反 1..=127 防零失音规范"
                )
            }
            Self::VelocityOutOfRange { value, min, max } => {
                write!(f, "力度值 {value} 超出有效范围 {min}..={max}")
            }
            Self::InvalidDeadzoneBounds {
                min_floor,
                max_ceiling,
            } => {
                write!(f, "死区边界无效：下限 {min_floor} 大于上限 {max_ceiling}")
            }
            Self::InvalidCompressionWindow {
                low_input,
                high_input,
            } => {
                write!(
                    f,
                    "输入动态窗无效：下界 {low_input} 必须小于上界 {high_input}"
                )
            }
            Self::InvalidOutputRange {
                low_output,
                high_output,
            } => {
                write!(
                    f,
                    "输出动态范围无效：下界 {low_output} 大于上界 {high_output}"
                )
            }
            Self::InvalidRatioBps {
                ratio_bps,
                min,
                max,
            } => {
                write!(f, "缩放倍率 {ratio_bps} 基点超出允许范围 {min}..={max}")
            }
            Self::InvalidBlendBps { blend_bps } => {
                write!(f, "混合权重 {blend_bps} 基点超出 0..=10000 范围")
            }
            Self::InvalidPivotVelocity { pivot } => {
                write!(f, "枢轴力度 {pivot} 超出 1..=127 范围")
            }
            Self::InvalidFixedTarget { target } => {
                write!(f, "固定力度目标值 {target} 超出 1..=127 范围")
            }
            Self::InvalidMakeupOffset { offset } => {
                write!(f, "补偿偏置 {offset} 超出 -126..=126 范围")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号 {channel} 超出 0..=15 范围")
            }
            Self::EventBatchTooLarge { count, max } => {
                write!(f, "单批音符事件数 {count} 超过上限 {max}")
            }
            Self::EmptyEventBatch => write!(f, "音符事件批次为空，无法执行重映射统计"),
            Self::ZeroNoteOnDropDetected { note_id } => {
                write!(f, "音符 {note_id} 重映射后力度跌落为 0，触发防零失音阻断")
            }
        }
    }
}

impl Error for VelocityRemapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityRoundingMode {
    NearestHalfUp,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZeroVelocityPolicy {
    Reject,
    LiftToMinFloor,
    PreserveAsNoteOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityDeadzone {
    pub min_floor: u8,
    pub max_ceiling: u8,
    pub zero_policy: ZeroVelocityPolicy,
}

impl VelocityDeadzone {
    pub fn new(
        min_floor: u8,
        max_ceiling: u8,
        zero_policy: ZeroVelocityPolicy,
    ) -> Result<Self, VelocityRemapError> {
        let zone = Self {
            min_floor,
            max_ceiling,
            zero_policy,
        };
        zone.validate()?;
        Ok(zone)
    }

    pub fn standard() -> Self {
        Self {
            min_floor: MIN_NOTE_ON_VELOCITY,
            max_ceiling: MAX_MIDI_VELOCITY,
            zero_policy: ZeroVelocityPolicy::LiftToMinFloor,
        }
    }

    pub fn validate(&self) -> Result<(), VelocityRemapError> {
        if self.min_floor < MIN_NOTE_ON_VELOCITY || self.min_floor > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::VelocityOutOfRange {
                value: self.min_floor,
                min: MIN_NOTE_ON_VELOCITY,
                max: MAX_MIDI_VELOCITY,
            });
        }
        if self.max_ceiling < MIN_NOTE_ON_VELOCITY || self.max_ceiling > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::VelocityOutOfRange {
                value: self.max_ceiling,
                min: MIN_NOTE_ON_VELOCITY,
                max: MAX_MIDI_VELOCITY,
            });
        }
        if self.min_floor > self.max_ceiling {
            return Err(VelocityRemapError::InvalidDeadzoneBounds {
                min_floor: self.min_floor,
                max_ceiling: self.max_ceiling,
            });
        }
        Ok(())
    }

    pub fn clamp_active(&self, value: i128) -> (u8, bool, bool) {
        let low = i128::from(self.min_floor);
        let high = i128::from(self.max_ceiling);
        if value < low {
            (self.min_floor, true, false)
        } else if value > high {
            (self.max_ceiling, false, true)
        } else {
            (value as u8, false, false)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedVelocitySpec {
    pub target_velocity: u8,
    pub blend_bps: u32,
    pub rounding: VelocityRoundingMode,
}

impl FixedVelocitySpec {
    pub fn hard(target_velocity: u8) -> Result<Self, VelocityRemapError> {
        let spec = Self {
            target_velocity,
            blend_bps: MAX_BLEND_BPS,
            rounding: VelocityRoundingMode::NearestHalfUp,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), VelocityRemapError> {
        if self.target_velocity < MIN_NOTE_ON_VELOCITY || self.target_velocity > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::InvalidFixedTarget {
                target: self.target_velocity,
            });
        }
        if self.blend_bps > MAX_BLEND_BPS {
            return Err(VelocityRemapError::InvalidBlendBps {
                blend_bps: self.blend_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinearRemapMode {
    Compress,
    Expand,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinearCompressExpandSpec {
    pub pivot: u8,
    pub ratio_bps: u32,
    pub mode: LinearRemapMode,
    pub input_low: u8,
    pub input_high: u8,
    pub output_low: u8,
    pub output_high: u8,
    pub makeup_offset: i16,
    pub rounding: VelocityRoundingMode,
}

impl LinearCompressExpandSpec {
    pub fn identity() -> Self {
        Self {
            pivot: 64,
            ratio_bps: UNIT_RATIO_BPS,
            mode: LinearRemapMode::Auto,
            input_low: MIN_NOTE_ON_VELOCITY,
            input_high: MAX_MIDI_VELOCITY,
            output_low: MIN_NOTE_ON_VELOCITY,
            output_high: MAX_MIDI_VELOCITY,
            makeup_offset: 0,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }
    }

    pub fn validate(&self) -> Result<(), VelocityRemapError> {
        if self.pivot < MIN_NOTE_ON_VELOCITY || self.pivot > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::InvalidPivotVelocity { pivot: self.pivot });
        }
        if self.input_low < MIN_NOTE_ON_VELOCITY
            || self.input_high > MAX_MIDI_VELOCITY
            || self.input_low >= self.input_high
        {
            return Err(VelocityRemapError::InvalidCompressionWindow {
                low_input: self.input_low,
                high_input: self.input_high,
            });
        }
        if self.output_low < MIN_NOTE_ON_VELOCITY || self.output_low > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::VelocityOutOfRange {
                value: self.output_low,
                min: MIN_NOTE_ON_VELOCITY,
                max: MAX_MIDI_VELOCITY,
            });
        }
        if self.output_high < MIN_NOTE_ON_VELOCITY || self.output_high > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::VelocityOutOfRange {
                value: self.output_high,
                min: MIN_NOTE_ON_VELOCITY,
                max: MAX_MIDI_VELOCITY,
            });
        }
        if self.output_low > self.output_high {
            return Err(VelocityRemapError::InvalidOutputRange {
                low_output: self.output_low,
                high_output: self.output_high,
            });
        }
        if self.makeup_offset < MIN_MAKEUP_OFFSET || self.makeup_offset > MAX_MAKEUP_OFFSET {
            return Err(VelocityRemapError::InvalidMakeupOffset {
                offset: self.makeup_offset,
            });
        }
        let (min_ratio, max_ratio) = match self.mode {
            LinearRemapMode::Compress => (MIN_RATIO_BPS, UNIT_RATIO_BPS),
            LinearRemapMode::Expand => (UNIT_RATIO_BPS, MAX_RATIO_BPS),
            LinearRemapMode::Auto => (MIN_RATIO_BPS, MAX_RATIO_BPS),
        };
        if self.ratio_bps < min_ratio || self.ratio_bps > max_ratio {
            return Err(VelocityRemapError::InvalidRatioBps {
                ratio_bps: self.ratio_bps,
                min: min_ratio,
                max: max_ratio,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityTransformMode {
    Identity,
    Fixed(FixedVelocitySpec),
    LinearCompressExpand(LinearCompressExpandSpec),
    FixedThenRemap {
        fixed: FixedVelocitySpec,
        remap: LinearCompressExpandSpec,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityRemapSpec {
    pub mode: VelocityTransformMode,
    pub deadzone: VelocityDeadzone,
    pub channel_filter: Option<u8>,
}

impl VelocityRemapSpec {
    pub fn validate(&self) -> Result<(), VelocityRemapError> {
        self.deadzone.validate()?;
        if let Some(ch) = self.channel_filter
            && ch > MAX_MIDI_CHANNEL
        {
            return Err(VelocityRemapError::InvalidChannel { channel: ch });
        }
        match self.mode {
            VelocityTransformMode::Identity => Ok(()),
            VelocityTransformMode::Fixed(fixed) => fixed.validate(),
            VelocityTransformMode::LinearCompressExpand(remap) => remap.validate(),
            VelocityTransformMode::FixedThenRemap { fixed, remap } => {
                fixed.validate()?;
                remap.validate()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiVelocityEvent {
    pub note_id: u64,
    pub tick: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityRemapOutcome {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub original_velocity: u8,
    pub remapped_velocity: u8,
    pub was_zero_input: bool,
    pub was_note_off_preserved: bool,
    pub was_floor_clamped: bool,
    pub was_ceiling_clamped: bool,
    pub was_bypassed_by_channel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityRemapReport {
    pub outcomes: Vec<VelocityRemapOutcome>,
    pub total_events: usize,
    pub remapped_count: usize,
    pub zero_lifted_count: usize,
    pub note_off_preserved_count: usize,
    pub floor_clamped_count: usize,
    pub ceiling_clamped_count: usize,
    pub bypassed_channel_count: usize,
    pub min_output_active: Option<u8>,
    pub max_output_active: Option<u8>,
    pub sum_input_active: u64,
    pub sum_output_active: u64,
    pub channel_counts: BTreeMap<u8, usize>,
    pub output_histogram: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityLookupTable {
    entries: [u8; LUT_LEN],
    zero_policy: ZeroVelocityPolicy,
}

impl VelocityLookupTable {
    pub fn entries(&self) -> &[u8; LUT_LEN] {
        &self.entries
    }

    pub fn zero_policy(&self) -> ZeroVelocityPolicy {
        self.zero_policy
    }

    pub fn lookup_rt(&self, raw_velocity: u8) -> u8 {
        let idx = usize::from(raw_velocity.min(MAX_MIDI_VELOCITY));
        self.entries[idx]
    }

    pub fn lookup_checked(&self, raw_velocity: u8) -> Result<u8, VelocityRemapError> {
        if raw_velocity > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::VelocityOutOfRange {
                value: raw_velocity,
                min: NOTE_OFF_VELOCITY,
                max: MAX_MIDI_VELOCITY,
            });
        }
        if raw_velocity == NOTE_OFF_VELOCITY && self.zero_policy == ZeroVelocityPolicy::Reject {
            return Err(VelocityRemapError::ZeroNoteOnVelocity { index: 0 });
        }
        Ok(self.entries[usize::from(raw_velocity)])
    }
}

fn div_round_i128(numerator: i128, denominator: i128, rounding: VelocityRoundingMode) -> i128 {
    match rounding {
        VelocityRoundingMode::Floor => numerator.div_euclid(denominator),
        VelocityRoundingMode::Ceil => {
            let q = numerator.div_euclid(denominator);
            let r = numerator.rem_euclid(denominator);
            if r > 0 { q + 1 } else { q }
        }
        VelocityRoundingMode::NearestHalfUp => {
            let double_q = numerator.div_euclid(denominator);
            let r = numerator.rem_euclid(denominator);
            if r * 2 >= denominator {
                double_q + 1
            } else {
                double_q
            }
        }
    }
}

fn apply_fixed(input: i128, fixed: FixedVelocitySpec) -> i128 {
    let target = i128::from(fixed.target_velocity);
    let blend = i128::from(fixed.blend_bps);
    let inv_blend = i128::from(MAX_BLEND_BPS) - blend;
    let numerator = input * inv_blend + target * blend;
    div_round_i128(numerator, i128::from(MAX_BLEND_BPS), fixed.rounding)
}

fn apply_linear_remap(input: i128, remap: LinearCompressExpandSpec) -> i128 {
    let in_low = i128::from(remap.input_low);
    let in_high = i128::from(remap.input_high);
    let out_low = i128::from(remap.output_low);
    let out_high = i128::from(remap.output_high);
    let clamped_in = input.clamp(in_low, in_high);
    let in_span = in_high - in_low;
    let out_span = out_high - out_low;
    let mapped = if in_span == out_span && in_low == out_low {
        clamped_in
    } else {
        out_low + div_round_i128((clamped_in - in_low) * out_span, in_span, remap.rounding)
    };
    let pivot = i128::from(remap.pivot);
    let scaled_delta = div_round_i128(
        (mapped - pivot) * i128::from(remap.ratio_bps),
        i128::from(UNIT_RATIO_BPS),
        remap.rounding,
    );
    pivot + scaled_delta + i128::from(remap.makeup_offset)
}

fn evaluate_active_raw(input_vel: u8, mode: VelocityTransformMode) -> i128 {
    let v = i128::from(input_vel);
    match mode {
        VelocityTransformMode::Identity => v,
        VelocityTransformMode::Fixed(fixed) => apply_fixed(v, fixed),
        VelocityTransformMode::LinearCompressExpand(remap) => apply_linear_remap(v, remap),
        VelocityTransformMode::FixedThenRemap { fixed, remap } => {
            let after_fixed = apply_fixed(v, fixed);
            apply_linear_remap(after_fixed, remap)
        }
    }
}

pub fn remap_single_velocity(
    raw_velocity: u8,
    spec: &VelocityRemapSpec,
    index: usize,
) -> Result<VelocityRemapOutcome, VelocityRemapError> {
    spec.validate()?;
    if raw_velocity > MAX_MIDI_VELOCITY {
        return Err(VelocityRemapError::VelocityOutOfRange {
            value: raw_velocity,
            min: NOTE_OFF_VELOCITY,
            max: MAX_MIDI_VELOCITY,
        });
    }
    if raw_velocity == NOTE_OFF_VELOCITY {
        match spec.deadzone.zero_policy {
            ZeroVelocityPolicy::Reject => {
                return Err(VelocityRemapError::ZeroNoteOnVelocity { index });
            }
            ZeroVelocityPolicy::PreserveAsNoteOff => {
                return Ok(VelocityRemapOutcome {
                    note_id: 0,
                    channel: 0,
                    pitch: 0,
                    original_velocity: NOTE_OFF_VELOCITY,
                    remapped_velocity: NOTE_OFF_VELOCITY,
                    was_zero_input: true,
                    was_note_off_preserved: true,
                    was_floor_clamped: false,
                    was_ceiling_clamped: false,
                    was_bypassed_by_channel: false,
                });
            }
            ZeroVelocityPolicy::LiftToMinFloor => {
                return Ok(VelocityRemapOutcome {
                    note_id: 0,
                    channel: 0,
                    pitch: 0,
                    original_velocity: NOTE_OFF_VELOCITY,
                    remapped_velocity: spec.deadzone.min_floor,
                    was_zero_input: true,
                    was_note_off_preserved: false,
                    was_floor_clamped: true,
                    was_ceiling_clamped: false,
                    was_bypassed_by_channel: false,
                });
            }
        }
    }
    let transformed = evaluate_active_raw(raw_velocity, spec.mode);
    let (clamped, floor_hit, ceil_hit) = spec.deadzone.clamp_active(transformed);
    Ok(VelocityRemapOutcome {
        note_id: 0,
        channel: 0,
        pitch: 0,
        original_velocity: raw_velocity,
        remapped_velocity: clamped,
        was_zero_input: false,
        was_note_off_preserved: false,
        was_floor_clamped: floor_hit,
        was_ceiling_clamped: ceil_hit,
        was_bypassed_by_channel: false,
    })
}

pub fn remap_event_batch(
    events: &[MidiVelocityEvent],
    spec: &VelocityRemapSpec,
) -> Result<VelocityRemapReport, VelocityRemapError> {
    spec.validate()?;
    if events.is_empty() {
        return Err(VelocityRemapError::EmptyEventBatch);
    }
    if events.len() > DEFAULT_MAX_EVENTS {
        return Err(VelocityRemapError::EventBatchTooLarge {
            count: events.len(),
            max: DEFAULT_MAX_EVENTS,
        });
    }
    let mut outcomes = Vec::with_capacity(events.len());
    let mut remapped_count = 0usize;
    let mut zero_lifted_count = 0usize;
    let mut note_off_preserved_count = 0usize;
    let mut floor_clamped_count = 0usize;
    let mut ceiling_clamped_count = 0usize;
    let mut bypassed_channel_count = 0usize;
    let mut min_output_active: Option<u8> = None;
    let mut max_output_active: Option<u8> = None;
    let mut sum_input_active = 0u64;
    let mut sum_output_active = 0u64;
    let mut channel_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut output_histogram: BTreeMap<u8, usize> = BTreeMap::new();

    for (index, event) in events.iter().enumerate() {
        if event.channel > MAX_MIDI_CHANNEL {
            return Err(VelocityRemapError::InvalidChannel {
                channel: event.channel,
            });
        }
        if event.pitch > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::VelocityOutOfRange {
                value: event.pitch,
                min: NOTE_OFF_VELOCITY,
                max: MAX_MIDI_VELOCITY,
            });
        }
        if event.velocity > MAX_MIDI_VELOCITY {
            return Err(VelocityRemapError::VelocityOutOfRange {
                value: event.velocity,
                min: NOTE_OFF_VELOCITY,
                max: MAX_MIDI_VELOCITY,
            });
        }
        *channel_counts.entry(event.channel).or_insert(0) += 1;

        let channel_match = spec.channel_filter.is_none_or(|ch| ch == event.channel);
        let outcome = if !channel_match {
            bypassed_channel_count += 1;
            VelocityRemapOutcome {
                note_id: event.note_id,
                channel: event.channel,
                pitch: event.pitch,
                original_velocity: event.velocity,
                remapped_velocity: event.velocity,
                was_zero_input: event.velocity == NOTE_OFF_VELOCITY,
                was_note_off_preserved: event.velocity == NOTE_OFF_VELOCITY,
                was_floor_clamped: false,
                was_ceiling_clamped: false,
                was_bypassed_by_channel: true,
            }
        } else {
            let mut single = remap_single_velocity(event.velocity, spec, index)?;
            single.note_id = event.note_id;
            single.channel = event.channel;
            single.pitch = event.pitch;
            if single.was_note_off_preserved {
                note_off_preserved_count += 1;
            } else {
                remapped_count += 1;
                if single.was_zero_input {
                    zero_lifted_count += 1;
                }
                if single.was_floor_clamped {
                    floor_clamped_count += 1;
                }
                if single.was_ceiling_clamped {
                    ceiling_clamped_count += 1;
                }
            }
            single
        };

        if !outcome.was_note_off_preserved {
            min_output_active = Some(min_output_active.map_or(outcome.remapped_velocity, |cur| {
                cur.min(outcome.remapped_velocity)
            }));
            max_output_active = Some(max_output_active.map_or(outcome.remapped_velocity, |cur| {
                cur.max(outcome.remapped_velocity)
            }));
            sum_input_active += u64::from(outcome.original_velocity);
            sum_output_active += u64::from(outcome.remapped_velocity);
        }
        *output_histogram
            .entry(outcome.remapped_velocity)
            .or_insert(0) += 1;
        outcomes.push(outcome);
    }

    verify_no_zero_note_on_drop(&outcomes)?;

    Ok(VelocityRemapReport {
        total_events: events.len(),
        remapped_count,
        zero_lifted_count,
        note_off_preserved_count,
        floor_clamped_count,
        ceiling_clamped_count,
        bypassed_channel_count,
        min_output_active,
        max_output_active,
        sum_input_active,
        sum_output_active,
        channel_counts,
        output_histogram,
        outcomes,
    })
}

pub fn compile_velocity_lut(
    spec: &VelocityRemapSpec,
) -> Result<VelocityLookupTable, VelocityRemapError> {
    spec.validate()?;
    let mut entries = [MIN_NOTE_ON_VELOCITY; LUT_LEN];
    entries[0] = match spec.deadzone.zero_policy {
        ZeroVelocityPolicy::PreserveAsNoteOff => NOTE_OFF_VELOCITY,
        ZeroVelocityPolicy::LiftToMinFloor | ZeroVelocityPolicy::Reject => spec.deadzone.min_floor,
    };
    let mut vel = MIN_NOTE_ON_VELOCITY;
    while vel <= MAX_MIDI_VELOCITY {
        let transformed = evaluate_active_raw(vel, spec.mode);
        let (clamped, _, _) = spec.deadzone.clamp_active(transformed);
        entries[usize::from(vel)] = clamped;
        vel += 1;
    }
    Ok(VelocityLookupTable {
        entries,
        zero_policy: spec.deadzone.zero_policy,
    })
}

pub fn verify_no_zero_note_on_drop(
    outcomes: &[VelocityRemapOutcome],
) -> Result<(), VelocityRemapError> {
    for outcome in outcomes {
        if !outcome.was_note_off_preserved && outcome.remapped_velocity == NOTE_OFF_VELOCITY {
            return Err(VelocityRemapError::ZeroNoteOnDropDetected {
                note_id: outcome.note_id,
            });
        }
    }
    Ok(())
}

pub fn is_monotonic_non_decreasing(lut: &VelocityLookupTable) -> bool {
    let entries = lut.entries();
    let mut idx = 2usize;
    while idx < LUT_LEN {
        if entries[idx] < entries[idx - 1] {
            return false;
        }
        idx += 1;
    }
    true
}

#[cfg(test)]
mod tests;
