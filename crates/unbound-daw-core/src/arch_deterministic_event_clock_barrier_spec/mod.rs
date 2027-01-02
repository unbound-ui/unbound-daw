use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_DRAIN_BLOCKS: usize = 65_536;
const PRIORITY_AUTOMATION: u16 = 10;
const PRIORITY_MIDI: u16 = 20;
const PRIORITY_AUDIO: u16 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarrierError {
    InvalidSampleRate(u32),
    InvalidBlockSize(usize),
    InvalidQuantizationSteps(u32),
    InvalidAudioSegment {
        start_offset: usize,
        frame_count: u64,
        block_size: usize,
    },
    InvalidEventDuration {
        frame: u64,
    },
    ClockBackwardSeek {
        current: u64,
        target: u64,
    },
    DuplicateSequenceId(u64),
    InvalidAutomationValue,
    InvalidGainValue,
    InvalidSubSampleOffset {
        numerator: u32,
        denominator: u32,
    },
    InvalidSubSampleFloat,
    InvalidSplitPoint {
        split_elapsed: u64,
        duration_frames: u64,
    },
    InvalidMidiValue {
        field: &'static str,
        value: i16,
    },
    DrainLimitExceeded(usize),
}

impl fmt::Display for BarrierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率必须大于 0，当前值为 {rate}")
            }
            Self::InvalidBlockSize(size) => {
                write!(f, "控制块长度必须大于 0，当前值为 {size}")
            }
            Self::InvalidQuantizationSteps(steps) => {
                write!(f, "亚采样量化阶数必须大于 0，当前值为 {steps}")
            }
            Self::InvalidAudioSegment {
                start_offset,
                frame_count,
                block_size,
            } => {
                write!(
                    f,
                    "音频分段参数越界：偏移 {start_offset}，帧数 {frame_count}，块大小 {block_size}"
                )
            }
            Self::InvalidEventDuration { frame } => {
                write!(f, "事件持续帧数必须大于 0，帧位置 {frame}")
            }
            Self::ClockBackwardSeek { current, target } => {
                write!(f, "采样时钟禁止回退：当前帧 {current}，目标帧 {target}")
            }
            Self::DuplicateSequenceId(seq_id) => {
                write!(f, "检测到重复的事件序列号：{seq_id}")
            }
            Self::InvalidAutomationValue => {
                write!(f, "自动化断点数值必须为有限浮点数")
            }
            Self::InvalidGainValue => {
                write!(f, "音频增益数值必须为有限浮点数")
            }
            Self::InvalidSubSampleOffset {
                numerator,
                denominator,
            } => {
                write!(f, "亚采样偏移无效：{numerator}/{denominator}")
            }
            Self::InvalidSubSampleFloat => {
                write!(f, "亚采样浮点偏移必须为有限数值且不小于 0")
            }
            Self::InvalidSplitPoint {
                split_elapsed,
                duration_frames,
            } => {
                write!(
                    f,
                    "切分位置无效：切分帧 {split_elapsed}，总持续帧 {duration_frames}"
                )
            }
            Self::InvalidMidiValue { field, value } => {
                write!(f, "MIDI 字段 {field} 取值越界：{value}")
            }
            Self::DrainLimitExceeded(limit) => {
                write!(f, "排空控制块超过上限 {limit}，已中止调度")
            }
        }
    }
}

impl std::error::Error for BarrierError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubSampleOffset {
    numerator: u32,
    denominator: u32,
}

impl SubSampleOffset {
    pub fn zero(denominator: u32) -> Result<Self, BarrierError> {
        Self::new(0, denominator)
    }

    pub fn new(numerator: u32, denominator: u32) -> Result<Self, BarrierError> {
        if denominator == 0 || numerator >= denominator {
            return Err(BarrierError::InvalidSubSampleOffset {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> u32 {
        self.numerator
    }

    pub fn denominator(self) -> u32 {
        self.denominator
    }

    pub fn as_fraction(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }
}

impl Ord for SubSampleOffset {
    fn cmp(&self, other: &Self) -> Ordering {
        let lhs = u128::from(self.numerator) * u128::from(other.denominator);
        let rhs = u128::from(other.numerator) * u128::from(self.denominator);
        lhs.cmp(&rhs)
            .then_with(|| self.denominator.cmp(&other.denominator))
    }
}

impl PartialOrd for SubSampleOffset {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizedOffset {
    frame_carry: u64,
    sub_sample: SubSampleOffset,
}

impl QuantizedOffset {
    pub fn frame_carry(self) -> u64 {
        self.frame_carry
    }

    pub fn sub_sample(self) -> SubSampleOffset {
        self.sub_sample
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleClock {
    sample_rate_hz: u32,
    block_size: usize,
    current_frame: u64,
    block_index: u64,
    quantization_steps: u32,
}

impl SampleClock {
    pub fn new(
        sample_rate_hz: u32,
        block_size: usize,
        quantization_steps: u32,
    ) -> Result<Self, BarrierError> {
        if sample_rate_hz == 0 {
            return Err(BarrierError::InvalidSampleRate(sample_rate_hz));
        }
        if block_size == 0 {
            return Err(BarrierError::InvalidBlockSize(block_size));
        }
        if quantization_steps == 0 {
            return Err(BarrierError::InvalidQuantizationSteps(quantization_steps));
        }
        Ok(Self {
            sample_rate_hz,
            block_size,
            current_frame: 0,
            block_index: 0,
            quantization_steps,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn block_index(&self) -> u64 {
        self.block_index
    }

    pub fn quantization_steps(&self) -> u32 {
        self.quantization_steps
    }

    pub fn block_end_frame(&self) -> u64 {
        self.current_frame.saturating_add(self.block_size as u64)
    }

    pub fn advance_block(&mut self) -> u64 {
        self.current_frame = self.block_end_frame();
        self.block_index = self.block_index.saturating_add(1);
        self.current_frame
    }

    pub fn seek_forward(&mut self, target_frame: u64) -> Result<(), BarrierError> {
        if target_frame < self.current_frame {
            return Err(BarrierError::ClockBackwardSeek {
                current: self.current_frame,
                target: target_frame,
            });
        }
        let delta = target_frame - self.current_frame;
        let step = self.block_size as u64;
        self.current_frame = target_frame;
        self.block_index = self.block_index.saturating_add(delta / step);
        Ok(())
    }

    pub fn frame_to_nanos(&self, frame: u64) -> u128 {
        (u128::from(frame) * 1_000_000_000u128) / u128::from(self.sample_rate_hz)
    }

    pub fn quantize_sub_sample(&self, offset: f64) -> Result<QuantizedOffset, BarrierError> {
        if !offset.is_finite() || offset < 0.0 {
            return Err(BarrierError::InvalidSubSampleFloat);
        }
        let whole = offset.floor();
        let frac = offset - whole;
        let steps_f64 = f64::from(self.quantization_steps);
        let scaled = (frac * steps_f64).round() as u64;
        let steps_u64 = u64::from(self.quantization_steps);
        let base_carry = whole as u64;
        if scaled >= steps_u64 {
            let extra = scaled / steps_u64;
            let rem = (scaled % steps_u64) as u32;
            Ok(QuantizedOffset {
                frame_carry: base_carry.saturating_add(extra),
                sub_sample: SubSampleOffset::new(rem, self.quantization_steps)?,
            })
        } else {
            Ok(QuantizedOffset {
                frame_carry: base_carry,
                sub_sample: SubSampleOffset::new(scaled as u32, self.quantization_steps)?,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EventDomain {
    Automation,
    Midi,
    Audio,
}

impl EventDomain {
    fn tag(self) -> u8 {
        match self {
            Self::Automation => 1,
            Self::Midi => 2,
            Self::Audio => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LateEventPolicy {
    ClampToBlockStart,
    DropLate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LanePriority(u16);

impl LanePriority {
    pub fn new(value: u16) -> Self {
        Self(value)
    }

    pub fn value(self) -> u16 {
        self.0
    }

    pub fn for_domain(domain: EventDomain) -> Self {
        match domain {
            EventDomain::Automation => Self(PRIORITY_AUTOMATION),
            EventDomain::Midi => Self(PRIORITY_MIDI),
            EventDomain::Audio => Self(PRIORITY_AUDIO),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TotalOrderKey {
    frame: u64,
    lane_priority: LanePriority,
    seq_id: u64,
}

impl TotalOrderKey {
    pub fn new(frame: u64, lane_priority: LanePriority, seq_id: u64) -> Self {
        Self {
            frame,
            lane_priority,
            seq_id,
        }
    }

    pub fn frame(self) -> u64 {
        self.frame
    }

    pub fn lane_priority(self) -> LanePriority {
        self.lane_priority
    }

    pub fn seq_id(self) -> u64 {
        self.seq_id
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSlicePayload {
    track_id: u32,
    channel_count: u16,
    sample_offset: usize,
    frame_count: u64,
    gain_bits: u64,
}

impl AudioSlicePayload {
    pub fn new(
        track_id: u32,
        channel_count: u16,
        sample_offset: usize,
        frame_count: u64,
        gain: f64,
    ) -> Result<Self, BarrierError> {
        if !gain.is_finite() {
            return Err(BarrierError::InvalidGainValue);
        }
        Ok(Self {
            track_id,
            channel_count,
            sample_offset,
            frame_count,
            gain_bits: normalize_f64_bits(gain),
        })
    }

    pub fn track_id(&self) -> u32 {
        self.track_id
    }

    pub fn channel_count(&self) -> u16 {
        self.channel_count
    }

    pub fn sample_offset(&self) -> usize {
        self.sample_offset
    }

    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    pub fn gain(&self) -> f64 {
        f64::from_bits(self.gain_bits)
    }

    pub fn split_at(&self, split_elapsed: u64) -> Result<(Self, Self), BarrierError> {
        if split_elapsed == 0 || split_elapsed >= self.frame_count {
            return Err(BarrierError::InvalidSplitPoint {
                split_elapsed,
                duration_frames: self.frame_count,
            });
        }
        let head = Self {
            track_id: self.track_id,
            channel_count: self.channel_count,
            sample_offset: self.sample_offset,
            frame_count: split_elapsed,
            gain_bits: self.gain_bits,
        };
        let tail = Self {
            track_id: self.track_id,
            channel_count: self.channel_count,
            sample_offset: self.sample_offset.saturating_add(split_elapsed as usize),
            frame_count: self.frame_count - split_elapsed,
            gain_bits: self.gain_bits,
        };
        Ok((head, tail))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEventKind {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8, velocity: u8 },
    ControlChange { controller: u8, value: u8 },
    PitchBend { value: i16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPayload {
    port_id: u16,
    channel: u8,
    kind: MidiEventKind,
}

impl MidiPayload {
    pub fn new(port_id: u16, channel: u8, kind: MidiEventKind) -> Result<Self, BarrierError> {
        if channel > 15 {
            return Err(BarrierError::InvalidMidiValue {
                field: "channel",
                value: i16::from(channel),
            });
        }
        match kind {
            MidiEventKind::NoteOn { note, velocity }
            | MidiEventKind::NoteOff { note, velocity } => {
                if note > 127 {
                    return Err(BarrierError::InvalidMidiValue {
                        field: "note",
                        value: i16::from(note),
                    });
                }
                if velocity > 127 {
                    return Err(BarrierError::InvalidMidiValue {
                        field: "velocity",
                        value: i16::from(velocity),
                    });
                }
            }
            MidiEventKind::ControlChange { controller, value } => {
                if controller > 127 {
                    return Err(BarrierError::InvalidMidiValue {
                        field: "controller",
                        value: i16::from(controller),
                    });
                }
                if value > 127 {
                    return Err(BarrierError::InvalidMidiValue {
                        field: "value",
                        value: i16::from(value),
                    });
                }
            }
            MidiEventKind::PitchBend { value } => {
                if !(-8192..=8191).contains(&value) {
                    return Err(BarrierError::InvalidMidiValue {
                        field: "pitch_bend",
                        value,
                    });
                }
            }
        }
        Ok(Self {
            port_id,
            channel,
            kind,
        })
    }

    pub fn port_id(&self) -> u16 {
        self.port_id
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn kind(&self) -> MidiEventKind {
        self.kind
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationCurve {
    Step,
    Linear,
    Hold,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPayload {
    param_id: u32,
    start_value_bits: u64,
    end_value_bits: u64,
    duration_frames: u64,
    curve: AutomationCurve,
}

impl AutomationPayload {
    pub fn new(
        param_id: u32,
        start_value: f64,
        end_value: f64,
        duration_frames: u64,
        curve: AutomationCurve,
    ) -> Result<Self, BarrierError> {
        if !start_value.is_finite() || !end_value.is_finite() {
            return Err(BarrierError::InvalidAutomationValue);
        }
        Ok(Self {
            param_id,
            start_value_bits: normalize_f64_bits(start_value),
            end_value_bits: normalize_f64_bits(end_value),
            duration_frames,
            curve,
        })
    }

    pub fn param_id(&self) -> u32 {
        self.param_id
    }

    pub fn start_value(&self) -> f64 {
        f64::from_bits(self.start_value_bits)
    }

    pub fn end_value(&self) -> f64 {
        f64::from_bits(self.end_value_bits)
    }

    pub fn duration_frames(&self) -> u64 {
        self.duration_frames
    }

    pub fn curve(&self) -> AutomationCurve {
        self.curve
    }

    pub fn evaluate_at(&self, elapsed_frames: u64) -> f64 {
        let start = self.start_value();
        let end = self.end_value();
        if self.duration_frames == 0 || elapsed_frames >= self.duration_frames {
            return match self.curve {
                AutomationCurve::Hold => start,
                AutomationCurve::Step | AutomationCurve::Linear => end,
            };
        }
        match self.curve {
            AutomationCurve::Step | AutomationCurve::Hold => start,
            AutomationCurve::Linear => {
                let ratio = (elapsed_frames as f64) / (self.duration_frames as f64);
                start + (end - start) * ratio
            }
        }
    }

    pub fn split_at(&self, split_elapsed: u64) -> Result<(Self, Self), BarrierError> {
        if split_elapsed == 0 || split_elapsed >= self.duration_frames {
            return Err(BarrierError::InvalidSplitPoint {
                split_elapsed,
                duration_frames: self.duration_frames,
            });
        }
        let mid_value = normalize_f64_bits(self.evaluate_at(split_elapsed));
        let head = Self {
            param_id: self.param_id,
            start_value_bits: self.start_value_bits,
            end_value_bits: mid_value,
            duration_frames: split_elapsed,
            curve: self.curve,
        };
        let tail = Self {
            param_id: self.param_id,
            start_value_bits: mid_value,
            end_value_bits: self.end_value_bits,
            duration_frames: self.duration_frames - split_elapsed,
            curve: self.curve,
        };
        Ok((head, tail))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventPayload {
    Audio(AudioSlicePayload),
    Midi(MidiPayload),
    Automation(AutomationPayload),
}

impl EventPayload {
    pub fn domain(&self) -> EventDomain {
        match self {
            Self::Audio(_) => EventDomain::Audio,
            Self::Midi(_) => EventDomain::Midi,
            Self::Automation(_) => EventDomain::Automation,
        }
    }

    pub fn span_frames(&self) -> u64 {
        match self {
            Self::Audio(slice) => slice.frame_count(),
            Self::Midi(_) => 0,
            Self::Automation(auto_ev) => auto_ev.duration_frames(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEnvelope {
    key: TotalOrderKey,
    domain: EventDomain,
    sub_sample: SubSampleOffset,
    payload: EventPayload,
    is_split_continuation: bool,
}

impl EventEnvelope {
    pub fn new(
        key: TotalOrderKey,
        sub_sample: SubSampleOffset,
        payload: EventPayload,
    ) -> Result<Self, BarrierError> {
        let domain = payload.domain();
        match &payload {
            EventPayload::Audio(slice) if slice.frame_count() == 0 => {
                return Err(BarrierError::InvalidEventDuration { frame: key.frame() });
            }
            EventPayload::Automation(auto_ev) if auto_ev.duration_frames() == 0 => {
                return Err(BarrierError::InvalidEventDuration { frame: key.frame() });
            }
            _ => {}
        }
        Ok(Self {
            key,
            domain,
            sub_sample,
            payload,
            is_split_continuation: false,
        })
    }

    pub fn key(&self) -> TotalOrderKey {
        self.key
    }

    pub fn domain(&self) -> EventDomain {
        self.domain
    }

    pub fn sub_sample(&self) -> SubSampleOffset {
        self.sub_sample
    }

    pub fn payload(&self) -> &EventPayload {
        &self.payload
    }

    pub fn is_split_continuation(&self) -> bool {
        self.is_split_continuation
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledEvent {
    order_key: TotalOrderKey,
    block_index: u64,
    block_frame_offset: usize,
    original_frame: u64,
    was_clamped: bool,
    is_split_fragment: bool,
    fragment_index: u32,
    domain: EventDomain,
    sub_sample: SubSampleOffset,
    payload: EventPayload,
}

impl ScheduledEvent {
    pub fn order_key(&self) -> TotalOrderKey {
        self.order_key
    }

    pub fn block_index(&self) -> u64 {
        self.block_index
    }

    pub fn block_frame_offset(&self) -> usize {
        self.block_frame_offset
    }

    pub fn original_frame(&self) -> u64 {
        self.original_frame
    }

    pub fn was_clamped(&self) -> bool {
        self.was_clamped
    }

    pub fn is_split_fragment(&self) -> bool {
        self.is_split_fragment
    }

    pub fn fragment_index(&self) -> u32 {
        self.fragment_index
    }

    pub fn domain(&self) -> EventDomain {
        self.domain
    }

    pub fn sub_sample(&self) -> SubSampleOffset {
        self.sub_sample
    }

    pub fn payload(&self) -> &EventPayload {
        &self.payload
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockReport {
    pub block_index: u64,
    pub block_start_frame: u64,
    pub block_end_frame: u64,
    pub scheduled_count: usize,
    pub audio_count: usize,
    pub midi_count: usize,
    pub automation_count: usize,
    pub clamped_late_count: usize,
    pub dropped_late_count: usize,
    pub split_carried_count: usize,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockOutput {
    pub events: Vec<ScheduledEvent>,
    pub report: BlockReport,
    pub deferred_count: usize,
}

#[derive(Debug, Clone)]
pub struct BlockBarrier {
    clock: SampleClock,
    late_policy: LateEventPolicy,
    pending: BTreeMap<TotalOrderKey, EventEnvelope>,
    seen_seq_ids: BTreeSet<u64>,
    fragment_counters: BTreeMap<u64, u32>,
    last_report: Option<BlockReport>,
}

impl BlockBarrier {
    pub fn new(clock: SampleClock, late_policy: LateEventPolicy) -> Self {
        Self {
            clock,
            late_policy,
            pending: BTreeMap::new(),
            seen_seq_ids: BTreeSet::new(),
            fragment_counters: BTreeMap::new(),
            last_report: None,
        }
    }

    pub fn clock(&self) -> &SampleClock {
        &self.clock
    }

    pub fn late_policy(&self) -> LateEventPolicy {
        self.late_policy
    }

    pub fn set_late_policy(&mut self, policy: LateEventPolicy) {
        self.late_policy = policy;
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn last_report(&self) -> Option<&BlockReport> {
        self.last_report.as_ref()
    }

    pub fn enqueue(&mut self, event: EventEnvelope) -> Result<(), BarrierError> {
        let seq_id = event.key().seq_id();
        if self.seen_seq_ids.contains(&seq_id) {
            return Err(BarrierError::DuplicateSequenceId(seq_id));
        }
        self.seen_seq_ids.insert(seq_id);
        self.pending.insert(event.key(), event);
        Ok(())
    }

    pub fn enqueue_batch<I>(&mut self, events: I) -> Result<usize, BarrierError>
    where
        I: IntoIterator<Item = EventEnvelope>,
    {
        let mut count = 0usize;
        for event in events {
            self.enqueue(event)?;
            count += 1;
        }
        Ok(count)
    }

    pub fn process_next_block(&mut self) -> Result<BlockOutput, BarrierError> {
        let block_index = self.clock.block_index();
        let block_start = self.clock.current_frame();
        let block_end = self.clock.block_end_frame();
        let block_size = self.clock.block_size();
        let quant_steps = self.clock.quantization_steps();

        let previous = std::mem::take(&mut self.pending);
        let mut deferred: BTreeMap<TotalOrderKey, EventEnvelope> = BTreeMap::new();
        let mut scheduled: Vec<ScheduledEvent> = Vec::new();
        let mut clamped_late_count = 0usize;
        let mut dropped_late_count = 0usize;
        let mut split_carried_count = 0usize;

        for (orig_key, env) in previous {
            if orig_key.frame() >= block_end {
                deferred.insert(orig_key, env);
                continue;
            }

            let mut was_clamped = false;
            let effective_frame = if orig_key.frame() < block_start {
                match self.late_policy {
                    LateEventPolicy::DropLate => {
                        dropped_late_count += 1;
                        continue;
                    }
                    LateEventPolicy::ClampToBlockStart => {
                        was_clamped = true;
                        clamped_late_count += 1;
                        block_start
                    }
                }
            } else {
                orig_key.frame()
            };

            let offset_u64 = effective_frame - block_start;
            let block_frame_offset = offset_u64 as usize;
            let remaining_in_block = block_end - effective_frame;
            let effective_key =
                TotalOrderKey::new(effective_frame, orig_key.lane_priority(), orig_key.seq_id());
            let span = env.payload.span_frames();

            if span > remaining_in_block {
                let (head_payload, tail_payload) = split_payload(&env.payload, remaining_in_block)?;
                let frag_idx = self.next_fragment_index(orig_key.seq_id());
                scheduled.push(ScheduledEvent {
                    order_key: effective_key,
                    block_index,
                    block_frame_offset,
                    original_frame: orig_key.frame(),
                    was_clamped,
                    is_split_fragment: true,
                    fragment_index: frag_idx,
                    domain: env.domain,
                    sub_sample: if was_clamped {
                        SubSampleOffset::zero(quant_steps)?
                    } else {
                        env.sub_sample
                    },
                    payload: head_payload,
                });

                let tail_key =
                    TotalOrderKey::new(block_end, orig_key.lane_priority(), orig_key.seq_id());
                let tail_env = EventEnvelope {
                    key: tail_key,
                    domain: env.domain,
                    sub_sample: SubSampleOffset::zero(quant_steps)?,
                    payload: tail_payload,
                    is_split_continuation: true,
                };
                deferred.insert(tail_key, tail_env);
                split_carried_count += 1;
            } else {
                if block_frame_offset >= block_size {
                    return Err(BarrierError::InvalidAudioSegment {
                        start_offset: block_frame_offset,
                        frame_count: span,
                        block_size,
                    });
                }
                let is_frag = env.is_split_continuation;
                let frag_idx = if is_frag {
                    self.next_fragment_index(orig_key.seq_id())
                } else {
                    0
                };
                scheduled.push(ScheduledEvent {
                    order_key: effective_key,
                    block_index,
                    block_frame_offset,
                    original_frame: orig_key.frame(),
                    was_clamped,
                    is_split_fragment: is_frag,
                    fragment_index: frag_idx,
                    domain: env.domain,
                    sub_sample: if was_clamped {
                        SubSampleOffset::zero(quant_steps)?
                    } else {
                        env.sub_sample
                    },
                    payload: env.payload,
                });
            }
        }

        scheduled.sort_by_key(|ev| ev.order_key());

        let mut audio_count = 0usize;
        let mut midi_count = 0usize;
        let mut automation_count = 0usize;
        for ev in &scheduled {
            match ev.domain() {
                EventDomain::Audio => audio_count += 1,
                EventDomain::Midi => midi_count += 1,
                EventDomain::Automation => automation_count += 1,
            }
        }

        let checksum = compute_sequence_checksum(&scheduled);
        let report = BlockReport {
            block_index,
            block_start_frame: block_start,
            block_end_frame: block_end,
            scheduled_count: scheduled.len(),
            audio_count,
            midi_count,
            automation_count,
            clamped_late_count,
            dropped_late_count,
            split_carried_count,
            checksum,
        };

        self.pending = deferred;
        self.last_report = Some(report.clone());
        self.clock.advance_block();

        Ok(BlockOutput {
            events: scheduled,
            report,
            deferred_count: self.pending.len(),
        })
    }

    pub fn drain_all_blocks(&mut self) -> Result<Vec<BlockOutput>, BarrierError> {
        let mut outputs = Vec::new();
        while !self.pending.is_empty() {
            if outputs.len() >= MAX_DRAIN_BLOCKS {
                return Err(BarrierError::DrainLimitExceeded(MAX_DRAIN_BLOCKS));
            }
            outputs.push(self.process_next_block()?);
        }
        Ok(outputs)
    }

    pub fn validate_pending_order(&self) -> bool {
        let mut prev: Option<TotalOrderKey> = None;
        for key in self.pending.keys() {
            if let Some(p) = prev
                && p >= *key
            {
                return false;
            }
            prev = Some(*key);
        }
        true
    }

    fn next_fragment_index(&mut self, seq_id: u64) -> u32 {
        let entry = self.fragment_counters.entry(seq_id).or_insert(0);
        let current = *entry;
        *entry = entry.saturating_add(1);
        current
    }
}

pub fn verify_total_order(events: &[ScheduledEvent]) -> bool {
    for pair in events.windows(2) {
        if pair[0].order_key() >= pair[1].order_key() {
            return false;
        }
    }
    true
}

pub fn compute_sequence_checksum(events: &[ScheduledEvent]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for ev in events {
        hash = fnv1a_mix_u64(hash, ev.order_key().frame());
        hash = fnv1a_mix_u16(hash, ev.order_key().lane_priority().value());
        hash = fnv1a_mix_u64(hash, ev.order_key().seq_id());
        hash = fnv1a_mix_u64(hash, ev.block_index());
        hash = fnv1a_mix_u64(hash, ev.block_frame_offset() as u64);
        hash = fnv1a_mix_u8(hash, u8::from(ev.was_clamped()));
        hash = fnv1a_mix_u8(hash, u8::from(ev.is_split_fragment()));
        hash = fnv1a_mix_u32(hash, ev.fragment_index());
        hash = fnv1a_mix_u8(hash, ev.domain().tag());
        hash = fnv1a_mix_u32(hash, ev.sub_sample().numerator());
        hash = fnv1a_mix_u32(hash, ev.sub_sample().denominator());
        match ev.payload() {
            EventPayload::Audio(slice) => {
                hash = fnv1a_mix_u32(hash, slice.track_id());
                hash = fnv1a_mix_u16(hash, slice.channel_count());
                hash = fnv1a_mix_u64(hash, slice.sample_offset() as u64);
                hash = fnv1a_mix_u64(hash, slice.frame_count());
                hash = fnv1a_mix_u64(hash, slice.gain_bits);
            }
            EventPayload::Midi(midi) => {
                hash = fnv1a_mix_u16(hash, midi.port_id());
                hash = fnv1a_mix_u8(hash, midi.channel());
                match midi.kind() {
                    MidiEventKind::NoteOn { note, velocity } => {
                        hash = fnv1a_mix_u8(hash, 1);
                        hash = fnv1a_mix_u8(hash, note);
                        hash = fnv1a_mix_u8(hash, velocity);
                    }
                    MidiEventKind::NoteOff { note, velocity } => {
                        hash = fnv1a_mix_u8(hash, 2);
                        hash = fnv1a_mix_u8(hash, note);
                        hash = fnv1a_mix_u8(hash, velocity);
                    }
                    MidiEventKind::ControlChange { controller, value } => {
                        hash = fnv1a_mix_u8(hash, 3);
                        hash = fnv1a_mix_u8(hash, controller);
                        hash = fnv1a_mix_u8(hash, value);
                    }
                    MidiEventKind::PitchBend { value } => {
                        hash = fnv1a_mix_u8(hash, 4);
                        hash = fnv1a_mix_u16(hash, value as u16);
                    }
                }
            }
            EventPayload::Automation(auto_ev) => {
                hash = fnv1a_mix_u32(hash, auto_ev.param_id());
                hash = fnv1a_mix_u64(hash, auto_ev.start_value_bits);
                hash = fnv1a_mix_u64(hash, auto_ev.end_value_bits);
                hash = fnv1a_mix_u64(hash, auto_ev.duration_frames());
                let curve_tag = match auto_ev.curve() {
                    AutomationCurve::Step => 1,
                    AutomationCurve::Linear => 2,
                    AutomationCurve::Hold => 3,
                };
                hash = fnv1a_mix_u8(hash, curve_tag);
            }
        }
    }
    hash
}

pub fn verify_determinism(left: &BlockOutput, right: &BlockOutput) -> bool {
    left.report == right.report
        && left.events == right.events
        && left.deferred_count == right.deferred_count
}

fn split_payload(
    payload: &EventPayload,
    split_elapsed: u64,
) -> Result<(EventPayload, EventPayload), BarrierError> {
    match payload {
        EventPayload::Audio(slice) => {
            let (head, tail) = slice.split_at(split_elapsed)?;
            Ok((EventPayload::Audio(head), EventPayload::Audio(tail)))
        }
        EventPayload::Automation(auto_ev) => {
            let (head, tail) = auto_ev.split_at(split_elapsed)?;
            Ok((
                EventPayload::Automation(head),
                EventPayload::Automation(tail),
            ))
        }
        EventPayload::Midi(_) => Err(BarrierError::InvalidSplitPoint {
            split_elapsed,
            duration_frames: 0,
        }),
    }
}

fn normalize_f64_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0f64.to_bits()
    } else {
        value.to_bits()
    }
}

fn fnv1a_mix_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv1a_mix_u16(hash: u64, value: u16) -> u64 {
    let mut out = hash;
    for byte in value.to_le_bytes() {
        out = fnv1a_mix_u8(out, byte);
    }
    out
}

fn fnv1a_mix_u32(hash: u64, value: u32) -> u64 {
    let mut out = hash;
    for byte in value.to_le_bytes() {
        out = fnv1a_mix_u8(out, byte);
    }
    out
}

fn fnv1a_mix_u64(hash: u64, value: u64) -> u64 {
    let mut out = hash;
    for byte in value.to_le_bytes() {
        out = fnv1a_mix_u8(out, byte);
    }
    out
}
