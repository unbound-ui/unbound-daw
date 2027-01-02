use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_PPQ: u32 = 96;
const MAX_PPQ: u32 = 15_360;
const DEFAULT_PPQ: u32 = 960;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const DEFAULT_TEMPO_BPM: f64 = 120.0;
const MIN_CROSSFADE_MS: f64 = 1.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const DEFAULT_CROSSFADE_MS: f64 = 8.0;
const MAX_QUEUE_DEPTH_LIMIT: usize = 64;
const DEFAULT_QUEUE_DEPTH_LIMIT: usize = 16;
const MAX_ARRANGER_EXPANSION_LIMIT: usize = 512;
const MAX_ARRANGER_REPEAT_COUNT: u32 = 256;
const MAX_MIDI_CHANNELS: u8 = 16;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_SIMULATION_TRANSITIONS: usize = 2048;
const SUSTAIN_PEDAL_CC: u8 = 64;
const ALL_NOTES_OFF_CC: u8 = 123;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EQUAL_POWER_CHECKPOINTS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArrangerEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JumpRequestId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub enum JumpQuantizeSpecError {
    InvalidGridParameter(String),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    UnsortedTimeSignatureChanges {
        previous_tick: u64,
        next_tick: u64,
    },
    DuplicateEntityId {
        entity_zh: &'static str,
        id: u64,
    },
    EmptyEntityName {
        entity_zh: &'static str,
        id: u64,
    },
    InvalidRange {
        entity_zh: &'static str,
        id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    TargetNotFound {
        entity_zh: &'static str,
        id: u64,
    },
    ArrangerStepOutOfBounds {
        step_index: usize,
        total_steps: usize,
    },
    InvalidQuantizeDivision(u32),
    NonFiniteCrossfadeParameter(&'static str),
    CrossfadeDurationOutOfRange {
        duration_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    CrossfadePreRollRatioOutOfRange(f64),
    CrossfadeExceedsHalfSegment {
        duration_ms: f64,
        max_allowed_ms: f64,
    },
    InvalidArrangerRepeat {
        entry_id: ArrangerEntryId,
        repeat_count: u32,
    },
    ArrangerExpansionLimitExceeded {
        actual: usize,
        limit: usize,
    },
    EmptyArrangerChain,
    QueueCapacityExceeded {
        limit: usize,
    },
    InvalidMidiNote {
        track_id: TrackId,
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    InvalidMidiGuardMargin {
        margin_ticks: u64,
        max_allowed_ticks: u64,
    },
    TickArithmeticOverflow,
    InvalidAdvanceTarget {
        current_tick: u64,
        target_tick: u64,
    },
    SimulationTransitionLimitExceeded {
        limit: usize,
    },
}

impl fmt::Display for JumpQuantizeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGridParameter(msg) => write!(f, "网格配置参数无效：{}", msg),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效（{}/{}），分子须为 1 至 32，分母须为 1/2/4/8/16/32",
                numerator, denominator
            ),
            Self::UnsortedTimeSignatureChanges {
                previous_tick,
                next_tick,
            } => write!(
                f,
                "变拍号事件时间点未严格递增：前项 {} 脉冲，后项 {} 脉冲",
                previous_tick, next_tick
            ),
            Self::DuplicateEntityId { entity_zh, id } => {
                write!(f, "{}编号重复：{}", entity_zh, id)
            }
            Self::EmptyEntityName { entity_zh, id } => {
                write!(f, "{} {} 的名称不能为空", entity_zh, id)
            }
            Self::InvalidRange {
                entity_zh,
                id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "{} {} 的起止范围无效：起始 {} 脉冲必须小于结束 {} 脉冲",
                entity_zh, id, start_tick, end_tick
            ),
            Self::TargetNotFound { entity_zh, id } => {
                write!(f, "找不到目标{}编号：{}", entity_zh, id)
            }
            Self::ArrangerStepOutOfBounds {
                step_index,
                total_steps,
            } => write!(
                f,
                "播放列表步进索引越界：请求第 {} 步，当前有效总步数为 {}",
                step_index, total_steps
            ),
            Self::InvalidQuantizeDivision(div) => {
                write!(f, "量化分频或小节倍数无效（{}），须为 1 至 64", div)
            }
            Self::NonFiniteCrossfadeParameter(field) => {
                write!(f, "音频微淡化参数「{}」包含非有限数值", field)
            }
            Self::CrossfadeDurationOutOfRange {
                duration_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "音频微淡化时长 {:.3} 毫秒超出允许范围（{:.1} 至 {:.1} 毫秒）",
                duration_ms, min_ms, max_ms
            ),
            Self::CrossfadePreRollRatioOutOfRange(ratio) => write!(
                f,
                "音频微淡化预读比例 {:.3} 无效，须位于 0.0 至 1.0 之间",
                ratio
            ),
            Self::CrossfadeExceedsHalfSegment {
                duration_ms,
                max_allowed_ms,
            } => write!(
                f,
                "音频微淡化时长 {:.3} 毫秒超过相邻可用片段半长上限 {:.3} 毫秒",
                duration_ms, max_allowed_ms
            ),
            Self::InvalidArrangerRepeat {
                entry_id,
                repeat_count,
            } => write!(
                f,
                "播放列表条目 {} 的重复次数无效（{}），允许范围为 1 至 {}",
                entry_id.0, repeat_count, MAX_ARRANGER_REPEAT_COUNT
            ),
            Self::ArrangerExpansionLimitExceeded { actual, limit } => {
                write!(
                    f,
                    "播放列表展开总步数（{}）超过安全上限（{}）",
                    actual, limit
                )
            }
            Self::EmptyArrangerChain => write!(f, "播放列表不包含任何已启用的有效区间条目"),
            Self::QueueCapacityExceeded { limit } => {
                write!(f, "跳转排队队列已达上限（{} 条），无法继续追加", limit)
            }
            Self::InvalidMidiNote {
                track_id,
                channel,
                pitch,
                velocity,
            } => write!(
                f,
                "轨道 {} 的活跃 MIDI 音符参数无效（通道 {}、音高 {}、力度 {}）",
                track_id.0, channel, pitch, velocity
            ),
            Self::InvalidMidiGuardMargin {
                margin_ticks,
                max_allowed_ticks,
            } => write!(
                f,
                "跨跳点 MIDI 保护提前量 {} 脉冲超过安全上限 {} 脉冲",
                margin_ticks, max_allowed_ticks
            ),
            Self::TickArithmeticOverflow => write!(f, "时间轴脉冲运算发生溢出"),
            Self::InvalidAdvanceTarget {
                current_tick,
                target_tick,
            } => write!(
                f,
                "推进目标时刻 {} 脉冲不能早于当前播放头位置 {} 脉冲",
                target_tick, current_tick
            ),
            Self::SimulationTransitionLimitExceeded { limit } => {
                write!(
                    f,
                    "单次时间轴推进触发的跳转次数超过安全上限（{} 次）",
                    limit
                )
            }
        }
    }
}

impl std::error::Error for JumpQuantizeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn validate(self) -> Result<(), JumpQuantizeSpecError> {
        let valid_den = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_den {
            return Err(JumpQuantizeSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn beat_ticks(self, ppq: u32) -> Result<u64, JumpQuantizeSpecError> {
        self.validate()?;
        let scaled = u64::from(ppq)
            .checked_mul(4)
            .ok_or(JumpQuantizeSpecError::TickArithmeticOverflow)?;
        let ticks = scaled / u64::from(self.denominator);
        if ticks == 0 {
            return Err(JumpQuantizeSpecError::InvalidGridParameter(format!(
                "每四分音符脉冲数 {} 过小",
                ppq
            )));
        }
        Ok(ticks)
    }

    pub fn bar_ticks(self, ppq: u32) -> Result<u64, JumpQuantizeSpecError> {
        let beat = self.beat_ticks(ppq)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(JumpQuantizeSpecError::TickArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureChange {
    pub at_tick: u64,
    pub signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MusicalGridSpec {
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub base_signature: TimeSignature,
    pub signature_changes: Vec<TimeSignatureChange>,
}

impl Default for MusicalGridSpec {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            tempo_bpm: DEFAULT_TEMPO_BPM,
            base_signature: TimeSignature::default(),
            signature_changes: Vec::new(),
        }
    }
}

impl MusicalGridSpec {
    pub fn validate(&self) -> Result<(), JumpQuantizeSpecError> {
        if self.ppq < MIN_PPQ || self.ppq > MAX_PPQ {
            return Err(JumpQuantizeSpecError::InvalidGridParameter(format!(
                "PPQ 须位于 {} 至 {} 之间，当前为 {}",
                MIN_PPQ, MAX_PPQ, self.ppq
            )));
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(JumpQuantizeSpecError::InvalidGridParameter(format!(
                "采样率须位于 {} 至 {} Hz 之间，当前为 {}",
                MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, self.sample_rate_hz
            )));
        }
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(JumpQuantizeSpecError::InvalidGridParameter(format!(
                "工程速度须为有限值且位于 {:.1} 至 {:.1} BPM 之间",
                MIN_TEMPO_BPM, MAX_TEMPO_BPM
            )));
        }
        self.base_signature.bar_ticks(self.ppq)?;

        let mut prev_tick: Option<u64> = None;
        for change in &self.signature_changes {
            change.signature.bar_ticks(self.ppq)?;
            if change.at_tick == 0 {
                return Err(JumpQuantizeSpecError::UnsortedTimeSignatureChanges {
                    previous_tick: 0,
                    next_tick: 0,
                });
            }
            if let Some(prev) = prev_tick
                && change.at_tick <= prev
            {
                return Err(JumpQuantizeSpecError::UnsortedTimeSignatureChanges {
                    previous_tick: prev,
                    next_tick: change.at_tick,
                });
            }
            prev_tick = Some(change.at_tick);
        }
        Ok(())
    }

    pub fn active_segment_at(&self, tick: u64) -> (u64, TimeSignature, Option<u64>) {
        let mut seg_start = 0u64;
        let mut sig = self.base_signature;
        let mut next_change = None;
        for change in &self.signature_changes {
            if change.at_tick <= tick {
                seg_start = change.at_tick;
                sig = change.signature;
            } else {
                next_change = Some(change.at_tick);
                break;
            }
        }
        (seg_start, sig, next_change)
    }

    fn align_in_segment(
        tick: u64,
        seg_start: u64,
        step: u64,
        next_change: Option<u64>,
    ) -> Result<u64, JumpQuantizeSpecError> {
        let offset = tick.saturating_sub(seg_start);
        let rem = offset % step;
        let candidate = if rem == 0 {
            tick
        } else {
            tick.checked_add(step - rem)
                .ok_or(JumpQuantizeSpecError::TickArithmeticOverflow)?
        };
        if let Some(limit) = next_change
            && candidate > limit
        {
            return Ok(limit);
        }
        Ok(candidate)
    }

    pub fn next_beat_boundary(&self, tick: u64) -> Result<u64, JumpQuantizeSpecError> {
        let (seg_start, sig, next_change) = self.active_segment_at(tick);
        let beat = sig.beat_ticks(self.ppq)?;
        Self::align_in_segment(tick, seg_start, beat, next_change)
    }

    pub fn next_subdivision_boundary(
        &self,
        tick: u64,
        divisor: u32,
    ) -> Result<u64, JumpQuantizeSpecError> {
        if divisor == 0 || divisor > 64 {
            return Err(JumpQuantizeSpecError::InvalidQuantizeDivision(divisor));
        }
        let (seg_start, sig, next_change) = self.active_segment_at(tick);
        let beat = sig.beat_ticks(self.ppq)?;
        let step = (beat / u64::from(divisor)).max(1);
        Self::align_in_segment(tick, seg_start, step, next_change)
    }

    pub fn next_bar_boundary(&self, tick: u64) -> Result<u64, JumpQuantizeSpecError> {
        self.next_multi_bar_boundary(tick, 1)
    }

    pub fn next_multi_bar_boundary(
        &self,
        tick: u64,
        bars: u32,
    ) -> Result<u64, JumpQuantizeSpecError> {
        if bars == 0 || bars > 64 {
            return Err(JumpQuantizeSpecError::InvalidQuantizeDivision(bars));
        }
        let (seg_start, sig, next_change) = self.active_segment_at(tick);
        let bar = sig.bar_ticks(self.ppq)?;
        let span = bar
            .checked_mul(u64::from(bars))
            .ok_or(JumpQuantizeSpecError::TickArithmeticOverflow)?;
        Self::align_in_segment(tick, seg_start, span, next_change)
    }

    pub fn bar_phase_offset(&self, tick: u64) -> Result<u64, JumpQuantizeSpecError> {
        let (seg_start, sig, _) = self.active_segment_at(tick);
        let bar = sig.bar_ticks(self.ppq)?;
        Ok(tick.saturating_sub(seg_start) % bar)
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> f64 {
        (ticks as f64) * (60_000.0 / self.tempo_bpm) / f64::from(self.ppq)
    }

    pub fn ms_to_samples(&self, ms: f64) -> u32 {
        let raw = (ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        if !raw.is_finite() || raw <= 0.0 {
            0
        } else if raw >= f64::from(u32::MAX) {
            u32::MAX
        } else {
            raw as u32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerKind {
    Cue,
    SectionStart,
    Rehearsal,
    LiveTrigger,
    ArrangerAnchor,
}

impl MarkerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Cue => "提示标记",
            Self::SectionStart => "段落起始",
            Self::Rehearsal => "排练记号",
            Self::LiveTrigger => "演出触发点",
            Self::ArrangerAnchor => "编曲锚点",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub name_zh: String,
    pub tick: u64,
    pub kind: MarkerKind,
    pub color_token_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JumpQuantizeMode {
    Immediate,
    Subdivision(u32),
    Beat,
    #[default]
    Bar,
    MultiBar(u32),
    RegionEnd,
    LoopEnd,
}

impl JumpQuantizeMode {
    pub fn validate(self) -> Result<(), JumpQuantizeSpecError> {
        match self {
            Self::Subdivision(n) | Self::MultiBar(n) if n == 0 || n > 64 => {
                Err(JumpQuantizeSpecError::InvalidQuantizeDivision(n))
            }
            _ => Ok(()),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即跳转",
            Self::Subdivision(_) => "细分网格量化",
            Self::Beat => "下一拍边界量化",
            Self::Bar => "下一小节边界量化",
            Self::MultiBar(_) => "多小节周期量化",
            Self::RegionEnd => "当前区间末尾量化",
            Self::LoopEnd => "当前循环末尾量化",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRegion {
    pub id: RegionId,
    pub name_zh: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub preferred_loop: bool,
    pub entry_quantize_override: Option<JumpQuantizeMode>,
}

impl TimelineRegion {
    pub fn length_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopBoundaryPolicy {
    #[default]
    StayInsideLoopOnWrap,
    BreakLoopOnExternalJump,
    RetargetToLoopStart,
    FinishCurrentLoopThenJump,
}

impl LoopBoundaryPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StayInsideLoopOnWrap => "循环边界无缝回绕",
            Self::BreakLoopOnExternalJump => "跳出循环时解除循环锁定",
            Self::RetargetToLoopStart => "外部跳转改向循环起点",
            Self::FinishCurrentLoopThenJump => "播完当前循环再执行跳转",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegionSpec {
    pub enabled: bool,
    pub start_tick: u64,
    pub end_tick: u64,
    pub boundary_policy: LoopBoundaryPolicy,
}

impl LoopRegionSpec {
    pub fn validate(self) -> Result<(), JumpQuantizeSpecError> {
        if self.start_tick >= self.end_tick {
            return Err(JumpQuantizeSpecError::InvalidRange {
                entity_zh: "循环区间",
                id: 0,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(())
    }

    pub fn contains_tick(self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpTarget {
    Marker(MarkerId),
    RegionStart(RegionId),
    RegionEnd(RegionId),
    ArrangerStep(usize),
    AbsoluteTick(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JumpQueueOverridePolicy {
    #[default]
    ReplacePending,
    KeepExisting,
    QueueFifo,
    CancelIfSameTarget,
    ImmediatePreempt,
}

impl JumpQueueOverridePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ReplacePending => "覆盖当前待执行目标",
            Self::KeepExisting => "保留已排队目标并忽略新请求",
            Self::QueueFifo => "按先进先出顺序排队衔接",
            Self::CancelIfSameTarget => "重复点选同一目标时取消排队",
            Self::ImmediatePreempt => "立即抢占并清空旧排队",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpRequest {
    pub request_id: JumpRequestId,
    pub submitted_at_tick: u64,
    pub target: JumpTarget,
    pub quantize: JumpQuantizeMode,
    pub override_policy: JumpQueueOverridePolicy,
    pub preserve_phase_offset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledJump {
    pub request_id: JumpRequestId,
    pub submitted_at_tick: u64,
    pub trigger_tick: u64,
    pub target: JumpTarget,
    pub resolved_destination_tick: u64,
    pub effective_quantize: JumpQuantizeMode,
    pub replaced_previous: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueDecision {
    Accepted(ScheduledJump),
    QueuedFifo {
        position: usize,
        scheduled: ScheduledJump,
    },
    KeptExisting {
        existing_request_id: JumpRequestId,
        ignored_request_id: JumpRequestId,
    },
    CancelledSameTarget {
        cancelled_request_id: JumpRequestId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrangerEntry {
    pub id: ArrangerEntryId,
    pub region_id: RegionId,
    pub repeat_count: u32,
    pub enabled: bool,
    pub transition_quantize: JumpQuantizeMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerChainSpec {
    pub entries: Vec<ArrangerEntry>,
    pub loop_chain: bool,
    pub max_expansion_steps: usize,
}

impl Default for ArrangerChainSpec {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            loop_chain: false,
            max_expansion_steps: MAX_ARRANGER_EXPANSION_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedArrangerStep {
    pub step_index: usize,
    pub entry_id: ArrangerEntryId,
    pub region_id: RegionId,
    pub region_name_zh: String,
    pub repeat_iteration: u32,
    pub total_repeats: u32,
    pub region_start_tick: u64,
    pub region_end_tick: u64,
    pub chain_start_tick: u64,
    pub chain_end_tick: u64,
    pub transition_quantize: JumpQuantizeMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangerExpansionReport {
    pub steps: Vec<ExpandedArrangerStep>,
    pub skipped_entries: Vec<ArrangerEntryId>,
    pub total_duration_ticks: u64,
    pub total_duration_ms: f64,
    pub loop_chain: bool,
    pub digest_fnv1a: u64,
}

pub fn expand_arranger_chain(
    chain: &ArrangerChainSpec,
    regions: &BTreeMap<RegionId, TimelineRegion>,
    grid: &MusicalGridSpec,
) -> Result<ArrangerExpansionReport, JumpQuantizeSpecError> {
    grid.validate()?;
    let limit = chain.max_expansion_steps.min(MAX_ARRANGER_EXPANSION_LIMIT);
    if limit == 0 {
        return Err(JumpQuantizeSpecError::ArrangerExpansionLimitExceeded {
            actual: 1,
            limit: 0,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut steps = Vec::new();
    let mut skipped_entries = Vec::new();
    let mut cursor_tick = 0u64;

    for entry in &chain.entries {
        if !seen_ids.insert(entry.id) {
            return Err(JumpQuantizeSpecError::DuplicateEntityId {
                entity_zh: "播放列表条目",
                id: entry.id.0,
            });
        }
        entry.transition_quantize.validate()?;
        if !entry.enabled {
            skipped_entries.push(entry.id);
            continue;
        }
        if entry.repeat_count == 0 || entry.repeat_count > MAX_ARRANGER_REPEAT_COUNT {
            return Err(JumpQuantizeSpecError::InvalidArrangerRepeat {
                entry_id: entry.id,
                repeat_count: entry.repeat_count,
            });
        }
        let region =
            regions
                .get(&entry.region_id)
                .ok_or(JumpQuantizeSpecError::TargetNotFound {
                    entity_zh: "区间",
                    id: entry.region_id.0,
                })?;
        let region_len = region.length_ticks();
        if region_len == 0 {
            return Err(JumpQuantizeSpecError::InvalidRange {
                entity_zh: "区间",
                id: region.id.0,
                start_tick: region.start_tick,
                end_tick: region.end_tick,
            });
        }

        let projected = steps.len().saturating_add(entry.repeat_count as usize);
        if projected > limit {
            return Err(JumpQuantizeSpecError::ArrangerExpansionLimitExceeded {
                actual: projected,
                limit,
            });
        }

        for rep in 1..=entry.repeat_count {
            let step_end = cursor_tick
                .checked_add(region_len)
                .ok_or(JumpQuantizeSpecError::TickArithmeticOverflow)?;
            steps.push(ExpandedArrangerStep {
                step_index: steps.len(),
                entry_id: entry.id,
                region_id: region.id,
                region_name_zh: region.name_zh.clone(),
                repeat_iteration: rep,
                total_repeats: entry.repeat_count,
                region_start_tick: region.start_tick,
                region_end_tick: region.end_tick,
                chain_start_tick: cursor_tick,
                chain_end_tick: step_end,
                transition_quantize: entry.transition_quantize,
            });
            cursor_tick = step_end;
        }
    }

    if steps.is_empty() {
        return Err(JumpQuantizeSpecError::EmptyArrangerChain);
    }

    let mut hash = FNV_OFFSET_BASIS;
    for step in &steps {
        hash = fnv1a_u64(hash, step.step_index as u64);
        hash = fnv1a_u64(hash, step.entry_id.0);
        hash = fnv1a_u64(hash, step.region_id.0);
        hash = fnv1a_u64(hash, u64::from(step.repeat_iteration));
        hash = fnv1a_u64(hash, step.chain_start_tick);
        hash = fnv1a_u64(hash, step.chain_end_tick);
    }
    hash = fnv1a_u64(hash, u64::from(chain.loop_chain));

    Ok(ArrangerExpansionReport {
        steps,
        skipped_entries,
        total_duration_ticks: cursor_tick,
        total_duration_ms: grid.ticks_to_ms(cursor_tick),
        loop_chain: chain.loop_chain,
        digest_fnv1a: hash,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveMidiNote {
    pub track_id: TrackId,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub sustain_held: bool,
}

impl ActiveMidiNote {
    pub fn validate(self) -> Result<(), JumpQuantizeSpecError> {
        if self.channel >= MAX_MIDI_CHANNELS
            || self.pitch > MAX_MIDI_PITCH
            || self.velocity > MAX_MIDI_VELOCITY
        {
            return Err(JumpQuantizeSpecError::InvalidMidiNote {
                track_id: self.track_id,
                channel: self.channel,
                pitch: self.pitch,
                velocity: self.velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiJumpGuardPolicy {
    pub pre_jump_margin_ticks: u64,
    pub emit_sustain_pedal_reset: bool,
    pub emit_pitch_bend_center: bool,
    pub emit_all_notes_off_fallback: bool,
    pub release_velocity: u8,
}

impl Default for MidiJumpGuardPolicy {
    fn default() -> Self {
        Self {
            pre_jump_margin_ticks: 4,
            emit_sustain_pedal_reset: true,
            emit_pitch_bend_center: true,
            emit_all_notes_off_fallback: false,
            release_velocity: 64,
        }
    }
}

impl MidiJumpGuardPolicy {
    pub fn validate(self, ppq: u32) -> Result<(), JumpQuantizeSpecError> {
        let max_margin = u64::from(ppq) / 4;
        if self.pre_jump_margin_ticks > max_margin {
            return Err(JumpQuantizeSpecError::InvalidMidiGuardMargin {
                margin_ticks: self.pre_jump_margin_ticks,
                max_allowed_ticks: max_margin,
            });
        }
        if self.release_velocity > MAX_MIDI_VELOCITY {
            return Err(JumpQuantizeSpecError::InvalidMidiNote {
                track_id: TrackId(0),
                channel: 0,
                pitch: 0,
                velocity: self.release_velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiProtectionEventKind {
    NoteOff { pitch: u8, release_velocity: u8 },
    ControlChange { controller: u8, value: u8 },
    PitchBendCenter,
    AllNotesOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiProtectionEvent {
    pub track_id: TrackId,
    pub channel: u8,
    pub emit_at_tick: u64,
    pub kind: MidiProtectionEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiJumpGuardReport {
    pub jump_tick: u64,
    pub destination_tick: u64,
    pub closed_note_count: usize,
    pub reset_channel_count: usize,
    pub events: Vec<MidiProtectionEvent>,
}

pub fn build_midi_jump_guard_plan(
    active_notes: &[ActiveMidiNote],
    policy: MidiJumpGuardPolicy,
    ppq: u32,
    jump_tick: u64,
    destination_tick: u64,
) -> Result<MidiJumpGuardReport, JumpQuantizeSpecError> {
    policy.validate(ppq)?;
    let emit_tick = jump_tick.saturating_sub(policy.pre_jump_margin_ticks);
    let mut dedup_notes: BTreeMap<(TrackId, u8, u8), bool> = BTreeMap::new();
    let mut touched_channels: BTreeSet<(TrackId, u8)> = BTreeSet::new();
    let mut sustain_channels: BTreeSet<(TrackId, u8)> = BTreeSet::new();

    for note in active_notes {
        note.validate()?;
        if note.start_tick > jump_tick {
            continue;
        }
        let key = (note.track_id, note.channel, note.pitch);
        let entry = dedup_notes.entry(key).or_insert(false);
        if note.sustain_held {
            *entry = true;
            sustain_channels.insert((note.track_id, note.channel));
        }
        touched_channels.insert((note.track_id, note.channel));
    }

    let mut events = Vec::new();
    let closed_note_count = dedup_notes.len();
    for ((track_id, channel, pitch), _) in dedup_notes {
        events.push(MidiProtectionEvent {
            track_id,
            channel,
            emit_at_tick: emit_tick,
            kind: MidiProtectionEventKind::NoteOff {
                pitch,
                release_velocity: policy.release_velocity,
            },
        });
    }

    let mut reset_channels: BTreeSet<(TrackId, u8)> = BTreeSet::new();
    for &(track_id, channel) in &touched_channels {
        if policy.emit_sustain_pedal_reset && sustain_channels.contains(&(track_id, channel)) {
            events.push(MidiProtectionEvent {
                track_id,
                channel,
                emit_at_tick: emit_tick,
                kind: MidiProtectionEventKind::ControlChange {
                    controller: SUSTAIN_PEDAL_CC,
                    value: 0,
                },
            });
            reset_channels.insert((track_id, channel));
        }
        if policy.emit_pitch_bend_center {
            events.push(MidiProtectionEvent {
                track_id,
                channel,
                emit_at_tick: emit_tick,
                kind: MidiProtectionEventKind::PitchBendCenter,
            });
            reset_channels.insert((track_id, channel));
        }
        if policy.emit_all_notes_off_fallback {
            events.push(MidiProtectionEvent {
                track_id,
                channel,
                emit_at_tick: emit_tick,
                kind: MidiProtectionEventKind::ControlChange {
                    controller: ALL_NOTES_OFF_CC,
                    value: 0,
                },
            });
            events.push(MidiProtectionEvent {
                track_id,
                channel,
                emit_at_tick: emit_tick,
                kind: MidiProtectionEventKind::AllNotesOff,
            });
            reset_channels.insert((track_id, channel));
        }
    }

    Ok(MidiJumpGuardReport {
        jump_tick,
        destination_tick,
        closed_note_count,
        reset_channel_count: reset_channels.len(),
        events,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MicroCrossfadeCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    RaisedCosine,
}

impl MicroCrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率余弦正弦曲线",
            Self::Linear => "线性交叉淡化曲线",
            Self::SCurve => "平滑 S 型曲线",
            Self::RaisedCosine => "升余弦汉宁窗曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicroCrossfadeSpec {
    pub duration_ms: f64,
    pub curve: MicroCrossfadeCurve,
    pub pre_roll_ratio: f64,
    pub zero_crossing_snap: bool,
    pub clamp_to_half_segment: bool,
}

impl Default for MicroCrossfadeSpec {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_CROSSFADE_MS,
            curve: MicroCrossfadeCurve::EqualPower,
            pre_roll_ratio: 0.5,
            zero_crossing_snap: true,
            clamp_to_half_segment: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValidatedMicroCrossfade {
    pub requested_ms: f64,
    pub effective_ms: f64,
    pub duration_samples: u32,
    pub pre_roll_samples: u32,
    pub post_roll_samples: u32,
    pub curve: MicroCrossfadeCurve,
    pub clamped: bool,
    pub max_energy_deviation: f64,
    pub zero_crossing_snap: bool,
}

pub fn evaluate_crossfade_gains(curve: MicroCrossfadeCurve, t: f64) -> (f64, f64) {
    let x = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match curve {
        MicroCrossfadeCurve::EqualPower => {
            let angle = x * core::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        MicroCrossfadeCurve::Linear => (1.0 - x, x),
        MicroCrossfadeCurve::SCurve => {
            let smooth = x * x * (3.0 - 2.0 * x);
            (1.0 - smooth, smooth)
        }
        MicroCrossfadeCurve::RaisedCosine => {
            let fade_in = 0.5 * (1.0 - (core::f64::consts::PI * x).cos());
            (1.0 - fade_in, fade_in)
        }
    }
}

pub fn validate_micro_crossfade(
    spec: MicroCrossfadeSpec,
    grid: &MusicalGridSpec,
    outgoing_remaining_ticks: Option<u64>,
    incoming_available_ticks: Option<u64>,
) -> Result<ValidatedMicroCrossfade, JumpQuantizeSpecError> {
    grid.validate()?;
    if !spec.duration_ms.is_finite() {
        return Err(JumpQuantizeSpecError::NonFiniteCrossfadeParameter(
            "微淡化时长",
        ));
    }
    if !spec.pre_roll_ratio.is_finite() {
        return Err(JumpQuantizeSpecError::NonFiniteCrossfadeParameter(
            "预读比例",
        ));
    }
    if spec.duration_ms < MIN_CROSSFADE_MS || spec.duration_ms > MAX_CROSSFADE_MS {
        return Err(JumpQuantizeSpecError::CrossfadeDurationOutOfRange {
            duration_ms: spec.duration_ms,
            min_ms: MIN_CROSSFADE_MS,
            max_ms: MAX_CROSSFADE_MS,
        });
    }
    if !(0.0..=1.0).contains(&spec.pre_roll_ratio) {
        return Err(JumpQuantizeSpecError::CrossfadePreRollRatioOutOfRange(
            spec.pre_roll_ratio,
        ));
    }

    let mut limit_ms = MAX_CROSSFADE_MS;
    for ticks in [outgoing_remaining_ticks, incoming_available_ticks]
        .into_iter()
        .flatten()
    {
        limit_ms = limit_ms.min(grid.ticks_to_ms(ticks) * 0.5);
    }

    let (effective_ms, clamped) = if spec.duration_ms > limit_ms {
        if spec.clamp_to_half_segment {
            (limit_ms.max(0.0), true)
        } else {
            return Err(JumpQuantizeSpecError::CrossfadeExceedsHalfSegment {
                duration_ms: spec.duration_ms,
                max_allowed_ms: limit_ms,
            });
        }
    } else {
        (spec.duration_ms, false)
    };

    let duration_samples = grid.ms_to_samples(effective_ms);
    let pre_roll_samples =
        ((f64::from(duration_samples) * spec.pre_roll_ratio).round() as u32).min(duration_samples);
    let post_roll_samples = duration_samples.saturating_sub(pre_roll_samples);

    let mut max_dev = 0.0f64;
    for idx in 0..=EQUAL_POWER_CHECKPOINTS {
        let t = (idx as f64) / (EQUAL_POWER_CHECKPOINTS as f64);
        let (out_g, in_g) = evaluate_crossfade_gains(spec.curve, t);
        let dev = match spec.curve {
            MicroCrossfadeCurve::EqualPower => (out_g * out_g + in_g * in_g - 1.0).abs(),
            _ => (out_g + in_g - 1.0).abs(),
        };
        max_dev = max_dev.max(dev);
    }

    Ok(ValidatedMicroCrossfade {
        requested_ms: spec.duration_ms,
        effective_ms,
        duration_samples,
        pre_roll_samples,
        post_roll_samples,
        curve: spec.curve,
        clamped,
        max_energy_deviation: max_dev,
        zero_crossing_snap: spec.zero_crossing_snap,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineJumpProjectSpec {
    pub grid: MusicalGridSpec,
    pub markers: BTreeMap<MarkerId, TimelineMarker>,
    pub regions: BTreeMap<RegionId, TimelineRegion>,
    pub loop_region: Option<LoopRegionSpec>,
    pub arranger_chain: Option<ArrangerChainSpec>,
    pub crossfade: MicroCrossfadeSpec,
    pub midi_guard: MidiJumpGuardPolicy,
    pub max_queue_depth: usize,
}

impl Default for TimelineJumpProjectSpec {
    fn default() -> Self {
        Self {
            grid: MusicalGridSpec::default(),
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            loop_region: None,
            arranger_chain: None,
            crossfade: MicroCrossfadeSpec::default(),
            midi_guard: MidiJumpGuardPolicy::default(),
            max_queue_depth: DEFAULT_QUEUE_DEPTH_LIMIT,
        }
    }
}

impl TimelineJumpProjectSpec {
    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), JumpQuantizeSpecError> {
        if marker.name_zh.trim().is_empty() {
            return Err(JumpQuantizeSpecError::EmptyEntityName {
                entity_zh: "标记点",
                id: marker.id.0,
            });
        }
        if self.markers.contains_key(&marker.id) {
            return Err(JumpQuantizeSpecError::DuplicateEntityId {
                entity_zh: "标记点",
                id: marker.id.0,
            });
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn add_region(&mut self, region: TimelineRegion) -> Result<(), JumpQuantizeSpecError> {
        if region.name_zh.trim().is_empty() {
            return Err(JumpQuantizeSpecError::EmptyEntityName {
                entity_zh: "区间",
                id: region.id.0,
            });
        }
        if region.start_tick >= region.end_tick {
            return Err(JumpQuantizeSpecError::InvalidRange {
                entity_zh: "区间",
                id: region.id.0,
                start_tick: region.start_tick,
                end_tick: region.end_tick,
            });
        }
        if let Some(q) = region.entry_quantize_override {
            q.validate()?;
        }
        if self.regions.contains_key(&region.id) {
            return Err(JumpQuantizeSpecError::DuplicateEntityId {
                entity_zh: "区间",
                id: region.id.0,
            });
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn validate(&self) -> Result<Option<ArrangerExpansionReport>, JumpQuantizeSpecError> {
        self.grid.validate()?;
        if self.max_queue_depth == 0 || self.max_queue_depth > MAX_QUEUE_DEPTH_LIMIT {
            return Err(JumpQuantizeSpecError::InvalidGridParameter(format!(
                "跳转排队容量须为 1 至 {}，当前为 {}",
                MAX_QUEUE_DEPTH_LIMIT, self.max_queue_depth
            )));
        }
        for (id, marker) in &self.markers {
            if marker.id != *id {
                return Err(JumpQuantizeSpecError::DuplicateEntityId {
                    entity_zh: "标记点",
                    id: marker.id.0,
                });
            }
            if marker.name_zh.trim().is_empty() {
                return Err(JumpQuantizeSpecError::EmptyEntityName {
                    entity_zh: "标记点",
                    id: marker.id.0,
                });
            }
        }
        for (id, region) in &self.regions {
            if region.id != *id {
                return Err(JumpQuantizeSpecError::DuplicateEntityId {
                    entity_zh: "区间",
                    id: region.id.0,
                });
            }
            if region.name_zh.trim().is_empty() {
                return Err(JumpQuantizeSpecError::EmptyEntityName {
                    entity_zh: "区间",
                    id: region.id.0,
                });
            }
            if region.start_tick >= region.end_tick {
                return Err(JumpQuantizeSpecError::InvalidRange {
                    entity_zh: "区间",
                    id: region.id.0,
                    start_tick: region.start_tick,
                    end_tick: region.end_tick,
                });
            }
            if let Some(q) = region.entry_quantize_override {
                q.validate()?;
            }
        }
        if let Some(loop_spec) = self.loop_region {
            loop_spec.validate()?;
        }
        self.midi_guard.validate(self.grid.ppq)?;
        let _ = validate_micro_crossfade(self.crossfade, &self.grid, None, None)?;
        match &self.arranger_chain {
            Some(chain) => Ok(Some(expand_arranger_chain(
                chain,
                &self.regions,
                &self.grid,
            )?)),
            None => Ok(None),
        }
    }

    pub fn containing_region(&self, tick: u64) -> Option<&TimelineRegion> {
        self.regions
            .values()
            .filter(|region| region.contains_tick(tick))
            .min_by_key(|region| (region.end_tick, region.id))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpExecutionReason {
    UserQuantizedRequest,
    LoopBoundaryWrap,
    ArrangerChainAdvance,
    ArrangerChainLoopWrap,
}

impl JumpExecutionReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserQuantizedRequest => "用户量化跳转触发",
            Self::LoopBoundaryWrap => "循环区间末尾无缝回绕",
            Self::ArrangerChainAdvance => "播放列表顺序衔接跳转",
            Self::ArrangerChainLoopWrap => "播放列表末尾循环回绕",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExecutedJumpEvent {
    pub sequence_index: usize,
    pub request_id: Option<JumpRequestId>,
    pub reason: JumpExecutionReason,
    pub from_tick: u64,
    pub to_tick: u64,
    pub crossfade: ValidatedMicroCrossfade,
    pub midi_guard: MidiJumpGuardReport,
    pub loop_unlocked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineJumpAuditReport {
    pub playhead_tick: u64,
    pub active_loop_enabled: bool,
    pub pending_request_id: Option<JumpRequestId>,
    pub queued_fifo_count: usize,
    pub executed_jump_count: usize,
    pub total_closed_midi_notes: usize,
    pub clamped_crossfade_count: usize,
    pub arranger_step_index: Option<usize>,
    pub digest_fnv1a: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct TimelineJumpScheduler {
    spec: TimelineJumpProjectSpec,
    expanded_arranger: Option<ArrangerExpansionReport>,
    playhead_tick: u64,
    loop_enabled: bool,
    active_pending: Option<ScheduledJump>,
    fifo_queue: Vec<ScheduledJump>,
    active_notes: Vec<ActiveMidiNote>,
    arranger_cursor: Option<usize>,
    history: Vec<ExecutedJumpEvent>,
}

impl TimelineJumpScheduler {
    pub fn new(spec: TimelineJumpProjectSpec) -> Result<Self, JumpQuantizeSpecError> {
        let expanded_arranger = spec.validate()?;
        let loop_enabled = spec.loop_region.map(|l| l.enabled).unwrap_or(false);
        let initial_tick = expanded_arranger
            .as_ref()
            .and_then(|r| r.steps.first())
            .map(|s| s.region_start_tick)
            .unwrap_or(0);
        let arranger_cursor = expanded_arranger.as_ref().map(|_| 0usize);
        Ok(Self {
            spec,
            expanded_arranger,
            playhead_tick: initial_tick,
            loop_enabled,
            active_pending: None,
            fifo_queue: Vec::new(),
            active_notes: Vec::new(),
            arranger_cursor,
            history: Vec::new(),
        })
    }

    pub fn playhead_tick(&self) -> u64 {
        self.playhead_tick
    }

    pub fn is_loop_enabled(&self) -> bool {
        self.loop_enabled
    }

    pub fn pending_jump(&self) -> Option<ScheduledJump> {
        self.active_pending
    }

    pub fn fifo_queue(&self) -> &[ScheduledJump] {
        &self.fifo_queue
    }

    pub fn history(&self) -> &[ExecutedJumpEvent] {
        &self.history
    }

    pub fn set_playhead(&mut self, tick: u64) {
        self.playhead_tick = tick;
    }

    pub fn set_loop_enabled(&mut self, enabled: bool) {
        if self.spec.loop_region.is_some() {
            self.loop_enabled = enabled;
        }
    }

    pub fn register_active_note(
        &mut self,
        note: ActiveMidiNote,
    ) -> Result<(), JumpQuantizeSpecError> {
        note.validate()?;
        self.active_notes.push(note);
        Ok(())
    }

    pub fn cancel_pending(&mut self) -> Option<ScheduledJump> {
        let removed = self.active_pending.take();
        if !self.fifo_queue.is_empty() {
            self.active_pending = Some(self.fifo_queue.remove(0));
        }
        removed
    }

    fn resolve_target_tick(
        &self,
        target: JumpTarget,
        reference_tick: u64,
        preserve_phase_offset: bool,
    ) -> Result<(u64, Option<JumpQuantizeMode>), JumpQuantizeSpecError> {
        let (base_tick, override_q, region_len) =
            match target {
                JumpTarget::Marker(id) => {
                    let marker = self.spec.markers.get(&id).ok_or(
                        JumpQuantizeSpecError::TargetNotFound {
                            entity_zh: "标记点",
                            id: id.0,
                        },
                    )?;
                    (marker.tick, None, None)
                }
                JumpTarget::RegionStart(id) => {
                    let region = self.spec.regions.get(&id).ok_or(
                        JumpQuantizeSpecError::TargetNotFound {
                            entity_zh: "区间",
                            id: id.0,
                        },
                    )?;
                    (
                        region.start_tick,
                        region.entry_quantize_override,
                        Some(region.length_ticks()),
                    )
                }
                JumpTarget::RegionEnd(id) => {
                    let region = self.spec.regions.get(&id).ok_or(
                        JumpQuantizeSpecError::TargetNotFound {
                            entity_zh: "区间",
                            id: id.0,
                        },
                    )?;
                    (region.end_tick, region.entry_quantize_override, None)
                }
                JumpTarget::ArrangerStep(idx) => {
                    let report = self.expanded_arranger.as_ref().ok_or(
                        JumpQuantizeSpecError::ArrangerStepOutOfBounds {
                            step_index: idx,
                            total_steps: 0,
                        },
                    )?;
                    let step = report.steps.get(idx).ok_or(
                        JumpQuantizeSpecError::ArrangerStepOutOfBounds {
                            step_index: idx,
                            total_steps: report.steps.len(),
                        },
                    )?;
                    let len = step.region_end_tick.saturating_sub(step.region_start_tick);
                    (
                        step.region_start_tick,
                        Some(step.transition_quantize),
                        Some(len),
                    )
                }
                JumpTarget::AbsoluteTick(tick) => (tick, None, None),
            };

        let mut dest = base_tick;
        if preserve_phase_offset {
            let phase = self.spec.grid.bar_phase_offset(reference_tick)?;
            let bounded_phase = match region_len {
                Some(len) if len > 0 => phase % len,
                _ => phase,
            };
            dest = base_tick
                .checked_add(bounded_phase)
                .ok_or(JumpQuantizeSpecError::TickArithmeticOverflow)?;
        }

        if let Some(loop_spec) = self.spec.loop_region
            && self.loop_enabled
            && loop_spec.boundary_policy == LoopBoundaryPolicy::RetargetToLoopStart
            && !loop_spec.contains_tick(dest)
        {
            dest = loop_spec.start_tick;
        }

        Ok((dest, override_q))
    }

    fn compute_trigger_tick(
        &self,
        from_tick: u64,
        quantize: JumpQuantizeMode,
    ) -> Result<u64, JumpQuantizeSpecError> {
        quantize.validate()?;
        let raw_trigger = match quantize {
            JumpQuantizeMode::Immediate => from_tick,
            JumpQuantizeMode::Subdivision(div) => {
                self.spec.grid.next_subdivision_boundary(from_tick, div)?
            }
            JumpQuantizeMode::Beat => self.spec.grid.next_beat_boundary(from_tick)?,
            JumpQuantizeMode::Bar => self.spec.grid.next_bar_boundary(from_tick)?,
            JumpQuantizeMode::MultiBar(bars) => {
                self.spec.grid.next_multi_bar_boundary(from_tick, bars)?
            }
            JumpQuantizeMode::RegionEnd => match self.spec.containing_region(from_tick) {
                Some(region) => region.end_tick,
                None => self.spec.grid.next_bar_boundary(from_tick)?,
            },
            JumpQuantizeMode::LoopEnd => match self.spec.loop_region {
                Some(loop_spec) if self.loop_enabled && loop_spec.contains_tick(from_tick) => {
                    loop_spec.end_tick
                }
                _ => self.spec.grid.next_bar_boundary(from_tick)?,
            },
        };

        if let Some(loop_spec) = self.spec.loop_region
            && self.loop_enabled
            && loop_spec.boundary_policy == LoopBoundaryPolicy::FinishCurrentLoopThenJump
            && loop_spec.contains_tick(from_tick)
            && raw_trigger < loop_spec.end_tick
            && quantize != JumpQuantizeMode::Immediate
        {
            return Ok(loop_spec.end_tick);
        }

        Ok(raw_trigger)
    }

    pub fn submit_jump(
        &mut self,
        request: JumpRequest,
    ) -> Result<QueueDecision, JumpQuantizeSpecError> {
        request.quantize.validate()?;
        let anchor_tick = request.submitted_at_tick.max(self.playhead_tick);
        let (dest_tick, target_override_q) =
            self.resolve_target_tick(request.target, anchor_tick, request.preserve_phase_offset)?;

        let effective_quantize = match request.override_policy {
            JumpQueueOverridePolicy::ImmediatePreempt => JumpQuantizeMode::Immediate,
            _ => match request.quantize {
                JumpQuantizeMode::Immediate => JumpQuantizeMode::Immediate,
                other => target_override_q.unwrap_or(other),
            },
        };

        let trigger_tick = self.compute_trigger_tick(anchor_tick, effective_quantize)?;
        let mut scheduled = ScheduledJump {
            request_id: request.request_id,
            submitted_at_tick: anchor_tick,
            trigger_tick,
            target: request.target,
            resolved_destination_tick: dest_tick,
            effective_quantize,
            replaced_previous: false,
        };

        match request.override_policy {
            JumpQueueOverridePolicy::ReplacePending => {
                scheduled.replaced_previous = self.active_pending.is_some();
                self.active_pending = Some(scheduled);
                Ok(QueueDecision::Accepted(scheduled))
            }
            JumpQueueOverridePolicy::KeepExisting => {
                if let Some(existing) = self.active_pending {
                    Ok(QueueDecision::KeptExisting {
                        existing_request_id: existing.request_id,
                        ignored_request_id: request.request_id,
                    })
                } else {
                    self.active_pending = Some(scheduled);
                    Ok(QueueDecision::Accepted(scheduled))
                }
            }
            JumpQueueOverridePolicy::CancelIfSameTarget => {
                if let Some(existing) = self.active_pending {
                    if existing.target == request.target {
                        self.active_pending = None;
                        return Ok(QueueDecision::CancelledSameTarget {
                            cancelled_request_id: existing.request_id,
                        });
                    }
                    scheduled.replaced_previous = true;
                }
                self.active_pending = Some(scheduled);
                Ok(QueueDecision::Accepted(scheduled))
            }
            JumpQueueOverridePolicy::ImmediatePreempt => {
                scheduled.replaced_previous =
                    self.active_pending.is_some() || !self.fifo_queue.is_empty();
                self.fifo_queue.clear();
                self.active_pending = Some(scheduled);
                Ok(QueueDecision::Accepted(scheduled))
            }
            JumpQueueOverridePolicy::QueueFifo => {
                if self.active_pending.is_none() {
                    self.active_pending = Some(scheduled);
                    Ok(QueueDecision::Accepted(scheduled))
                } else if self.fifo_queue.len() + 1 >= self.spec.max_queue_depth {
                    Err(JumpQuantizeSpecError::QueueCapacityExceeded {
                        limit: self.spec.max_queue_depth,
                    })
                } else {
                    self.fifo_queue.push(scheduled);
                    Ok(QueueDecision::QueuedFifo {
                        position: self.fifo_queue.len(),
                        scheduled,
                    })
                }
            }
        }
    }

    fn execute_transition(
        &mut self,
        request_id: Option<JumpRequestId>,
        reason: JumpExecutionReason,
        from_tick: u64,
        to_tick: u64,
        target: Option<JumpTarget>,
    ) -> Result<ExecutedJumpEvent, JumpQuantizeSpecError> {
        let outgoing_remaining = self
            .spec
            .containing_region(from_tick)
            .map(|r| r.end_tick.saturating_sub(from_tick).max(1));
        let incoming_available = self
            .spec
            .containing_region(to_tick)
            .map(|r| r.end_tick.saturating_sub(to_tick).max(1));

        let crossfade = validate_micro_crossfade(
            self.spec.crossfade,
            &self.spec.grid,
            outgoing_remaining,
            incoming_available,
        )?;
        let midi_guard = build_midi_jump_guard_plan(
            &self.active_notes,
            self.spec.midi_guard,
            self.spec.grid.ppq,
            from_tick,
            to_tick,
        )?;
        self.active_notes.retain(|n| n.start_tick > from_tick);

        let mut loop_unlocked = false;
        if let Some(loop_spec) = self.spec.loop_region
            && self.loop_enabled
            && reason == JumpExecutionReason::UserQuantizedRequest
            && loop_spec.boundary_policy == LoopBoundaryPolicy::BreakLoopOnExternalJump
            && !loop_spec.contains_tick(to_tick)
        {
            self.loop_enabled = false;
            loop_unlocked = true;
        }

        if let Some(JumpTarget::ArrangerStep(idx)) = target {
            self.arranger_cursor = Some(idx);
        }

        self.playhead_tick = to_tick;
        let event = ExecutedJumpEvent {
            sequence_index: self.history.len(),
            request_id,
            reason,
            from_tick,
            to_tick,
            crossfade,
            midi_guard,
            loop_unlocked,
        };
        self.history.push(event.clone());
        Ok(event)
    }

    pub fn advance_by(
        &mut self,
        delta_ticks: u64,
    ) -> Result<Vec<ExecutedJumpEvent>, JumpQuantizeSpecError> {
        let mut remaining = delta_ticks;
        let mut executed = Vec::new();
        let mut guard_counter = 0usize;

        while remaining > 0
            || self
                .active_pending
                .map(|p| p.trigger_tick == self.playhead_tick)
                .unwrap_or(false)
        {
            if guard_counter >= MAX_SIMULATION_TRANSITIONS {
                return Err(JumpQuantizeSpecError::SimulationTransitionLimitExceeded {
                    limit: MAX_SIMULATION_TRANSITIONS,
                });
            }

            let horizon = self
                .playhead_tick
                .checked_add(remaining)
                .ok_or(JumpQuantizeSpecError::TickArithmeticOverflow)?;

            let pending_tick = self
                .active_pending
                .filter(|p| p.trigger_tick >= self.playhead_tick && p.trigger_tick <= horizon)
                .map(|p| p.trigger_tick);

            let loop_wrap_tick = self.spec.loop_region.and_then(|l| {
                if self.loop_enabled
                    && self.playhead_tick >= l.start_tick
                    && self.playhead_tick < l.end_tick
                    && l.end_tick <= horizon
                {
                    Some(l.end_tick)
                } else {
                    None
                }
            });

            let arranger_end_tick = self.current_arranger_step_end_within(horizon);
            let Some(event_tick) = [pending_tick, loop_wrap_tick, arranger_end_tick]
                .into_iter()
                .flatten()
                .min()
            else {
                self.playhead_tick = horizon;
                break;
            };

            remaining = remaining.saturating_sub(event_tick.saturating_sub(self.playhead_tick));
            self.playhead_tick = event_tick;
            guard_counter += 1;

            if pending_tick == Some(event_tick)
                && let Some(pending) = self.active_pending.take()
            {
                let ev = self.execute_transition(
                    Some(pending.request_id),
                    JumpExecutionReason::UserQuantizedRequest,
                    event_tick,
                    pending.resolved_destination_tick,
                    Some(pending.target),
                )?;
                executed.push(ev);
                if !self.fifo_queue.is_empty() {
                    let mut next = self.fifo_queue.remove(0);
                    next.trigger_tick =
                        self.compute_trigger_tick(self.playhead_tick, next.effective_quantize)?;
                    self.active_pending = Some(next);
                }
                continue;
            }

            if loop_wrap_tick == Some(event_tick)
                && let Some(loop_spec) = self.spec.loop_region
            {
                let ev = self.execute_transition(
                    None,
                    JumpExecutionReason::LoopBoundaryWrap,
                    event_tick,
                    loop_spec.start_tick,
                    None,
                )?;
                executed.push(ev);
                continue;
            }

            if arranger_end_tick == Some(event_tick)
                && let Some((next_idx, next_start, is_wrap)) = self.next_arranger_transition()
            {
                self.arranger_cursor = Some(next_idx);
                let reason = if is_wrap {
                    JumpExecutionReason::ArrangerChainLoopWrap
                } else {
                    JumpExecutionReason::ArrangerChainAdvance
                };
                let ev = self.execute_transition(None, reason, event_tick, next_start, None)?;
                executed.push(ev);
                continue;
            }

            if remaining == 0 {
                break;
            }
        }

        Ok(executed)
    }

    pub fn advance_to(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<ExecutedJumpEvent>, JumpQuantizeSpecError> {
        if target_tick < self.playhead_tick {
            return Err(JumpQuantizeSpecError::InvalidAdvanceTarget {
                current_tick: self.playhead_tick,
                target_tick,
            });
        }
        self.advance_by(target_tick.saturating_sub(self.playhead_tick))
    }

    fn current_arranger_step_end_within(&self, horizon: u64) -> Option<u64> {
        let report = self.expanded_arranger.as_ref()?;
        let idx = self.arranger_cursor?;
        let step = report.steps.get(idx)?;
        if idx + 1 >= report.steps.len() && !report.loop_chain {
            return None;
        }
        if self.playhead_tick >= step.region_start_tick
            && self.playhead_tick < step.region_end_tick
            && step.region_end_tick <= horizon
        {
            Some(step.region_end_tick)
        } else {
            None
        }
    }

    fn next_arranger_transition(&self) -> Option<(usize, u64, bool)> {
        let report = self.expanded_arranger.as_ref()?;
        let idx = self.arranger_cursor?;
        if idx + 1 < report.steps.len() {
            Some((idx + 1, report.steps[idx + 1].region_start_tick, false))
        } else if report.loop_chain {
            Some((0, report.steps.first()?.region_start_tick, true))
        } else {
            None
        }
    }

    pub fn audit_report(&self) -> TimelineJumpAuditReport {
        let total_closed_midi_notes: usize = self
            .history
            .iter()
            .map(|ev| ev.midi_guard.closed_note_count)
            .sum();
        let clamped_crossfade_count = self
            .history
            .iter()
            .filter(|ev| ev.crossfade.clamped)
            .count();

        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.playhead_tick);
        hash = fnv1a_u64(hash, u64::from(self.loop_enabled));
        hash = fnv1a_u64(hash, self.history.len() as u64);
        for ev in &self.history {
            hash = fnv1a_u64(hash, ev.sequence_index as u64);
            hash = fnv1a_u64(hash, ev.from_tick);
            hash = fnv1a_u64(hash, ev.to_tick);
            hash = fnv1a_u64(hash, u64::from(ev.crossfade.duration_samples));
            hash = fnv1a_u64(hash, ev.midi_guard.closed_note_count as u64);
        }

        let summary_zh = format!(
            "当前播放头 {} 脉冲，累计执行 {} 次量化/无缝跳转，关闭跨跳点 MIDI 音符 {} 个，微淡化钳位 {} 次，队列剩余 {} 条",
            self.playhead_tick,
            self.history.len(),
            total_closed_midi_notes,
            clamped_crossfade_count,
            self.fifo_queue.len()
        );

        TimelineJumpAuditReport {
            playhead_tick: self.playhead_tick,
            active_loop_enabled: self.loop_enabled,
            pending_request_id: self.active_pending.map(|p| p.request_id),
            queued_fifo_count: self.fifo_queue.len(),
            executed_jump_count: self.history.len(),
            total_closed_midi_notes,
            clamped_crossfade_count,
            arranger_step_index: self.arranger_cursor,
            digest_fnv1a: hash,
            summary_zh,
        }
    }
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
