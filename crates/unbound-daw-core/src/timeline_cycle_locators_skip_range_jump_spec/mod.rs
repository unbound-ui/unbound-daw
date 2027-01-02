use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 22_050;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_FADE_FRAMES: u32 = 64;
const MAX_FADE_FRAMES: u32 = 4_800;
const DEFAULT_MAX_HISTORY: usize = 256;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocatorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkipRangeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(u32);

impl SampleRateHz {
    pub fn new(hz: u32) -> Result<Self, JumpError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(JumpError::InvalidSampleRate(hz));
        }
        Ok(Self(hz))
    }

    pub fn value(&self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelinePosition {
    pub tick: u64,
    pub frame: u64,
}

impl TimelinePosition {
    pub fn new(tick: u64, frame: u64) -> Self {
        Self { tick, frame }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocatorMode {
    Disabled,
    Cycle,
    SkipRange,
}

impl LocatorMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Disabled => "已禁用",
            Self::Cycle => "循环播放",
            Self::SkipRange => "反向跳过区间",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum CrossfadeShape {
    #[default]
    EqualPower,
    Linear,
    RaisedCosine,
    Hanning,
}

impl CrossfadeShape {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::Linear => "线性",
            Self::RaisedCosine => "升余弦",
            Self::Hanning => "汉宁窗",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpDirection {
    BackwardToLeft,
    ForwardOverSkip,
    ManualSeek,
}

impl JumpDirection {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::BackwardToLeft => "回跳至左定位点",
            Self::ForwardOverSkip => "正向跳过区间",
            Self::ManualSeek => "手动重定位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpTriggerKind {
    CycleWrap,
    SkipBypass,
    ChainedSkipBypass,
    InvertedLocatorSkip,
    ManualRelocate,
}

impl JumpTriggerKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::CycleWrap => "循环边界回卷",
            Self::SkipBypass => "跳过区间绕行",
            Self::ChainedSkipBypass => "级联跳过绕行",
            Self::InvertedLocatorSkip => "反向定位点跳过",
            Self::ManualRelocate => "手动定位跳转",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ZeroCrossPolicy {
    Disabled,
    #[default]
    NearestWithinWindow,
    RisingOnly,
    FallingOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookaheadConfig {
    pub fade_frames: u32,
    pub pre_roll_frames: u32,
    pub zero_cross_window_frames: u32,
    pub zero_cross_policy: ZeroCrossPolicy,
    pub fade_shape: CrossfadeShape,
    pub max_chained_jumps: u32,
    pub declick_tail_frames: u32,
    pub min_cycle_span_ticks: u64,
    pub min_skip_span_ticks: u64,
}

impl Default for LookaheadConfig {
    fn default() -> Self {
        Self {
            fade_frames: 256,
            pre_roll_frames: 128,
            zero_cross_window_frames: 240,
            zero_cross_policy: ZeroCrossPolicy::NearestWithinWindow,
            fade_shape: CrossfadeShape::EqualPower,
            max_chained_jumps: 16,
            declick_tail_frames: 64,
            min_cycle_span_ticks: 120,
            min_skip_span_ticks: 60,
        }
    }
}

impl LookaheadConfig {
    pub fn validate(&self) -> Result<(), JumpError> {
        if !(MIN_FADE_FRAMES..=MAX_FADE_FRAMES).contains(&self.fade_frames) {
            return Err(JumpError::InvalidFadeFrames {
                value: self.fade_frames,
                min: MIN_FADE_FRAMES,
                max: MAX_FADE_FRAMES,
            });
        }
        if self.max_chained_jumps == 0 {
            return Err(JumpError::ChainedJumpLimitExceeded { limit: 0 });
        }
        if self.min_cycle_span_ticks == 0 {
            return Err(JumpError::InvalidLocatorSpan {
                left: 0,
                right: 0,
                min_span: 1,
            });
        }
        if self.min_skip_span_ticks == 0 {
            return Err(JumpError::InvalidSkipRange {
                id: 0,
                start: 0,
                end: 0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocatorPair {
    pub id: LocatorId,
    pub left_tick: u64,
    pub right_tick: u64,
    pub enabled: bool,
    pub allow_inverted_skip: bool,
    pub label: String,
}

impl Default for LocatorPair {
    fn default() -> Self {
        Self {
            id: LocatorId(1),
            left_tick: 0,
            right_tick: 1920,
            enabled: false,
            allow_inverted_skip: true,
            label: String::from("主循环定位点"),
        }
    }
}

impl LocatorPair {
    pub fn is_inverted(&self) -> bool {
        self.left_tick > self.right_tick
    }

    pub fn is_degenerate(&self) -> bool {
        self.left_tick == self.right_tick
    }

    pub fn normalized_span(&self) -> (u64, u64) {
        if self.left_tick <= self.right_tick {
            (self.left_tick, self.right_tick)
        } else {
            (self.right_tick, self.left_tick)
        }
    }

    pub fn span_ticks(&self) -> u64 {
        let (lo, hi) = self.normalized_span();
        hi.saturating_sub(lo)
    }

    pub fn mode(&self) -> LocatorMode {
        if !self.enabled || self.is_degenerate() {
            LocatorMode::Disabled
        } else if self.is_inverted() {
            LocatorMode::SkipRange
        } else {
            LocatorMode::Cycle
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSkipRange {
    pub id: SkipRangeId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub enabled: bool,
    pub priority: u32,
    pub label: String,
    pub fade_override: Option<CrossfadeShape>,
}

impl NamedSkipRange {
    pub fn span_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossMatch {
    pub offset_frames: usize,
    pub polarity: i8,
    pub abs_amplitude: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSegment {
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub output_offset_ticks: u64,
    pub length_ticks: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpEvent {
    pub sequence: u64,
    pub direction: JumpDirection,
    pub trigger: JumpTriggerKind,
    pub from_tick: u64,
    pub to_tick: u64,
    pub skipped_range_id: Option<SkipRangeId>,
    pub fade_frames: u32,
    pub fade_shape: CrossfadeShape,
    pub zero_cross_offset: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockJumpPlan {
    pub block_start_tick: u64,
    pub block_length_ticks: u64,
    pub next_cursor_tick: u64,
    pub segments: Vec<PlannedSegment>,
    pub jumps: Vec<JumpEvent>,
    pub total_covered_ticks: u64,
    pub audit_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JumpError {
    InvalidSampleRate(u32),
    InvalidFadeFrames {
        value: u32,
        min: u32,
        max: u32,
    },
    InvalidLocatorSpan {
        left: u64,
        right: u64,
        min_span: u64,
    },
    InvertedLocatorsDisabled {
        left: u64,
        right: u64,
    },
    InvalidSkipRange {
        id: u64,
        start: u64,
        end: u64,
    },
    DuplicateSkipRange(u64),
    SkipRangeNotFound(u64),
    ChainedJumpLimitExceeded {
        limit: u32,
    },
    ZeroLengthAudioBlock,
    TickOverflow,
    InvalidGainValue,
    EmptyWaveformWindow,
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for JumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(hz) => {
                write!(
                    f,
                    "采样率超出允许范围（{MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹）：{hz}"
                )
            }
            Self::InvalidFadeFrames { value, min, max } => {
                write!(f, "淡化帧数超出允许范围（{min} 至 {max}）：{value}")
            }
            Self::InvalidLocatorSpan {
                left,
                right,
                min_span,
            } => {
                write!(
                    f,
                    "定位点跨度过小（左={left}，右={right}，最小跨度={min_span}）"
                )
            }
            Self::InvertedLocatorsDisabled { left, right } => {
                write!(f, "已禁止反向定位点跳过模式（左={left}，右={right}）")
            }
            Self::InvalidSkipRange { id, start, end } => {
                write!(f, "跳过区间定义无效（编号={id}，起={start}，止={end}）")
            }
            Self::DuplicateSkipRange(id) => write!(f, "跳过区间编号已存在：{id}"),
            Self::SkipRangeNotFound(id) => write!(f, "未找到指定跳过区间：{id}"),
            Self::ChainedJumpLimitExceeded { limit } => {
                write!(f, "单块级联跳转次数超出上限：{limit}")
            }
            Self::ZeroLengthAudioBlock => write!(f, "音频块长度必须大于零"),
            Self::TickOverflow => write!(f, "时间刻度计算发生溢出"),
            Self::InvalidGainValue => write!(f, "交叉淡化进度参数必须为 0 至 1 之间的有限数值"),
            Self::EmptyWaveformWindow => write!(f, "波形采样窗口不能为空"),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "规格修订号冲突（预期={expected}，当前={actual}）")
            }
        }
    }
}

impl std::error::Error for JumpError {}

#[derive(Debug, Clone)]
struct ActiveSkipInterval {
    start_tick: u64,
    end_tick: u64,
    primary_id: Option<SkipRangeId>,
    from_inverted_locator: bool,
    fade_shape: CrossfadeShape,
}

#[derive(Debug, Clone)]
pub struct CycleSkipJumpSpec {
    sample_rate: SampleRateHz,
    config: LookaheadConfig,
    locators: LocatorPair,
    skip_ranges: BTreeMap<SkipRangeId, NamedSkipRange>,
    revision: u64,
    next_sequence: u64,
    jump_history: Vec<JumpEvent>,
    cycle_wrap_count: u64,
    skip_bypass_count: u64,
    max_history: usize,
}

impl CycleSkipJumpSpec {
    pub fn new(sample_rate: SampleRateHz, config: LookaheadConfig) -> Result<Self, JumpError> {
        config.validate()?;
        Ok(Self {
            sample_rate,
            config,
            locators: LocatorPair::default(),
            skip_ranges: BTreeMap::new(),
            revision: 0,
            next_sequence: 1,
            jump_history: Vec::new(),
            cycle_wrap_count: 0,
            skip_bypass_count: 0,
            max_history: DEFAULT_MAX_HISTORY,
        })
    }

    pub fn sample_rate(&self) -> SampleRateHz {
        self.sample_rate
    }

    pub fn config(&self) -> &LookaheadConfig {
        &self.config
    }

    pub fn locators(&self) -> &LocatorPair {
        &self.locators
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn cycle_wrap_count(&self) -> u64 {
        self.cycle_wrap_count
    }

    pub fn skip_bypass_count(&self) -> u64 {
        self.skip_bypass_count
    }

    pub fn jump_history(&self) -> &[JumpEvent] {
        &self.jump_history
    }

    pub fn skip_ranges(&self) -> &BTreeMap<SkipRangeId, NamedSkipRange> {
        &self.skip_ranges
    }

    pub fn active_mode(&self) -> LocatorMode {
        self.locators.mode()
    }

    pub fn mode_label_zh(&self) -> &'static str {
        self.active_mode().label_zh()
    }

    pub fn set_max_history(&mut self, max_history: usize) {
        self.max_history = max_history.max(1);
        self.trim_history();
    }

    pub fn reset_telemetry(&mut self) {
        self.jump_history.clear();
        self.cycle_wrap_count = 0;
        self.skip_bypass_count = 0;
    }

    pub fn set_locators(
        &mut self,
        expected_revision: u64,
        left_tick: u64,
        right_tick: u64,
        enabled: bool,
        allow_inverted_skip: bool,
        label: String,
    ) -> Result<LocatorMode, JumpError> {
        self.check_revision(expected_revision)?;
        if enabled {
            if left_tick > right_tick && !allow_inverted_skip {
                return Err(JumpError::InvertedLocatorsDisabled {
                    left: left_tick,
                    right: right_tick,
                });
            }
            let min_span = if left_tick > right_tick {
                self.config.min_skip_span_ticks
            } else {
                self.config.min_cycle_span_ticks
            };
            let span = if left_tick <= right_tick {
                right_tick.saturating_sub(left_tick)
            } else {
                left_tick.saturating_sub(right_tick)
            };
            if span < min_span {
                return Err(JumpError::InvalidLocatorSpan {
                    left: left_tick,
                    right: right_tick,
                    min_span,
                });
            }
        }
        self.locators.left_tick = left_tick;
        self.locators.right_tick = right_tick;
        self.locators.enabled = enabled;
        self.locators.allow_inverted_skip = allow_inverted_skip;
        self.locators.label = label;
        self.bump_revision()?;
        Ok(self.locators.mode())
    }

    pub fn toggle_cycle_enabled(
        &mut self,
        expected_revision: u64,
        enabled: bool,
    ) -> Result<LocatorMode, JumpError> {
        self.check_revision(expected_revision)?;
        if enabled {
            if self.locators.is_inverted() && !self.locators.allow_inverted_skip {
                return Err(JumpError::InvertedLocatorsDisabled {
                    left: self.locators.left_tick,
                    right: self.locators.right_tick,
                });
            }
            let min_span = if self.locators.is_inverted() {
                self.config.min_skip_span_ticks
            } else {
                self.config.min_cycle_span_ticks
            };
            if self.locators.span_ticks() < min_span {
                return Err(JumpError::InvalidLocatorSpan {
                    left: self.locators.left_tick,
                    right: self.locators.right_tick,
                    min_span,
                });
            }
        }
        self.locators.enabled = enabled;
        self.bump_revision()?;
        Ok(self.locators.mode())
    }

    pub fn add_skip_range(
        &mut self,
        expected_revision: u64,
        range: NamedSkipRange,
    ) -> Result<(), JumpError> {
        self.check_revision(expected_revision)?;
        if range.end_tick <= range.start_tick
            || range.span_ticks() < self.config.min_skip_span_ticks
        {
            return Err(JumpError::InvalidSkipRange {
                id: range.id.0,
                start: range.start_tick,
                end: range.end_tick,
            });
        }
        if self.skip_ranges.contains_key(&range.id) {
            return Err(JumpError::DuplicateSkipRange(range.id.0));
        }
        self.skip_ranges.insert(range.id, range);
        self.bump_revision()?;
        Ok(())
    }

    pub fn remove_skip_range(
        &mut self,
        expected_revision: u64,
        id: SkipRangeId,
    ) -> Result<NamedSkipRange, JumpError> {
        self.check_revision(expected_revision)?;
        let removed = self
            .skip_ranges
            .remove(&id)
            .ok_or(JumpError::SkipRangeNotFound(id.0))?;
        self.bump_revision()?;
        Ok(removed)
    }

    pub fn set_skip_range_enabled(
        &mut self,
        expected_revision: u64,
        id: SkipRangeId,
        enabled: bool,
    ) -> Result<(), JumpError> {
        self.check_revision(expected_revision)?;
        let entry = self
            .skip_ranges
            .get_mut(&id)
            .ok_or(JumpError::SkipRangeNotFound(id.0))?;
        entry.enabled = enabled;
        self.bump_revision()?;
        Ok(())
    }

    pub fn merged_active_skip_ranges(&self) -> Vec<(u64, u64, Option<SkipRangeId>)> {
        self.build_active_skip_intervals()
            .into_iter()
            .map(|item| (item.start_tick, item.end_tick, item.primary_id))
            .collect()
    }

    pub fn plan_block(
        &mut self,
        start_tick: u64,
        block_length_ticks: u64,
    ) -> Result<BlockJumpPlan, JumpError> {
        if block_length_ticks == 0 {
            return Err(JumpError::ZeroLengthAudioBlock);
        }

        let active_skips = self.build_active_skip_intervals();
        let cycle_bounds = if self.locators.mode() == LocatorMode::Cycle {
            Some((self.locators.left_tick, self.locators.right_tick))
        } else {
            None
        };

        let mut cursor = start_tick;
        let mut remaining = block_length_ticks;
        let mut output_offset = 0_u64;
        let mut segments = Vec::new();
        let mut jumps = Vec::new();
        let mut jumps_in_block = 0_u32;

        while remaining > 0 {
            if let Some(skip) = active_skips
                .iter()
                .find(|s| cursor >= s.start_tick && cursor < s.end_tick)
            {
                jumps_in_block =
                    jumps_in_block
                        .checked_add(1)
                        .ok_or(JumpError::ChainedJumpLimitExceeded {
                            limit: self.config.max_chained_jumps,
                        })?;
                if jumps_in_block > self.config.max_chained_jumps {
                    return Err(JumpError::ChainedJumpLimitExceeded {
                        limit: self.config.max_chained_jumps,
                    });
                }
                let trigger = if skip.from_inverted_locator {
                    JumpTriggerKind::InvertedLocatorSkip
                } else if jumps.is_empty() {
                    JumpTriggerKind::SkipBypass
                } else {
                    JumpTriggerKind::ChainedSkipBypass
                };
                let event = self.record_jump_event(
                    JumpDirection::ForwardOverSkip,
                    trigger,
                    cursor,
                    skip.end_tick,
                    skip.primary_id,
                    skip.fade_shape,
                    None,
                );
                jumps.push(event);
                self.skip_bypass_count = self.skip_bypass_count.saturating_add(1);
                cursor = skip.end_tick;
                continue;
            }

            if let Some((cycle_left, cycle_right)) = cycle_bounds
                && cursor == cycle_right
            {
                jumps_in_block =
                    jumps_in_block
                        .checked_add(1)
                        .ok_or(JumpError::ChainedJumpLimitExceeded {
                            limit: self.config.max_chained_jumps,
                        })?;
                if jumps_in_block > self.config.max_chained_jumps {
                    return Err(JumpError::ChainedJumpLimitExceeded {
                        limit: self.config.max_chained_jumps,
                    });
                }
                let event = self.record_jump_event(
                    JumpDirection::BackwardToLeft,
                    JumpTriggerKind::CycleWrap,
                    cursor,
                    cycle_left,
                    None,
                    self.config.fade_shape,
                    None,
                );
                jumps.push(event);
                self.cycle_wrap_count = self.cycle_wrap_count.saturating_add(1);
                cursor = cycle_left;
                continue;
            }

            let block_end = cursor
                .checked_add(remaining)
                .ok_or(JumpError::TickOverflow)?;

            let next_skip_start = active_skips
                .iter()
                .filter(|s| s.start_tick > cursor && s.start_tick < block_end)
                .map(|s| s.start_tick)
                .min();

            let next_cycle_end = cycle_bounds.and_then(|(_, cycle_right)| {
                if cursor < cycle_right && cycle_right <= block_end {
                    Some(cycle_right)
                } else {
                    None
                }
            });

            let segment_end = match (next_skip_start, next_cycle_end) {
                (Some(s), Some(c)) => s.min(c),
                (Some(s), None) => s,
                (None, Some(c)) => c,
                (None, None) => block_end,
            };

            let seg_len = segment_end.saturating_sub(cursor);
            if seg_len == 0 {
                return Err(JumpError::ChainedJumpLimitExceeded {
                    limit: self.config.max_chained_jumps,
                });
            }

            let fade_ticks = self.config.fade_frames.min(u32::MAX) as u64;
            let fade_in_ticks = if jumps.is_empty() {
                0
            } else {
                fade_ticks.min(seg_len / 2)
            };
            let fade_out_ticks = if segment_end < block_end {
                fade_ticks.min(seg_len / 2)
            } else {
                0
            };

            segments.push(PlannedSegment {
                source_start_tick: cursor,
                source_end_tick: segment_end,
                output_offset_ticks: output_offset,
                length_ticks: seg_len,
                fade_in_ticks,
                fade_out_ticks,
            });

            output_offset = output_offset
                .checked_add(seg_len)
                .ok_or(JumpError::TickOverflow)?;
            remaining = remaining.saturating_sub(seg_len);
            cursor = segment_end;
        }

        let audit_digest =
            compute_plan_digest(start_tick, block_length_ticks, cursor, &segments, &jumps);
        Ok(BlockJumpPlan {
            block_start_tick: start_tick,
            block_length_ticks,
            next_cursor_tick: cursor,
            segments,
            jumps,
            total_covered_ticks: output_offset,
            audit_digest,
        })
    }

    pub fn plan_manual_relocate(
        &mut self,
        from_tick: u64,
        target_tick: u64,
        outgoing: &[f64],
        incoming: &[f64],
    ) -> Result<JumpEvent, JumpError> {
        if outgoing.is_empty() || incoming.is_empty() {
            return Err(JumpError::EmptyWaveformWindow);
        }
        let max_win = self.config.zero_cross_window_frames as usize;
        let zero_match = find_zero_crossing(incoming, self.config.zero_cross_policy, max_win);
        let offset = zero_match.map(|m| m.offset_frames);
        let event = self.record_jump_event(
            JumpDirection::ManualSeek,
            JumpTriggerKind::ManualRelocate,
            from_tick,
            target_tick,
            None,
            self.config.fade_shape,
            offset,
        );
        Ok(event)
    }

    pub fn verify_invariants(&self) -> Result<(), JumpError> {
        self.config.validate()?;
        if self.locators.enabled {
            let min_span = if self.locators.is_inverted() {
                self.config.min_skip_span_ticks
            } else {
                self.config.min_cycle_span_ticks
            };
            if self.locators.span_ticks() < min_span {
                return Err(JumpError::InvalidLocatorSpan {
                    left: self.locators.left_tick,
                    right: self.locators.right_tick,
                    min_span,
                });
            }
            if self.locators.is_inverted() && !self.locators.allow_inverted_skip {
                return Err(JumpError::InvertedLocatorsDisabled {
                    left: self.locators.left_tick,
                    right: self.locators.right_tick,
                });
            }
        }
        let mut seen_ids = BTreeSet::new();
        for (id, range) in &self.skip_ranges {
            if !seen_ids.insert(*id) {
                return Err(JumpError::DuplicateSkipRange(id.0));
            }
            if range.end_tick <= range.start_tick
                || range.span_ticks() < self.config.min_skip_span_ticks
            {
                return Err(JumpError::InvalidSkipRange {
                    id: id.0,
                    start: range.start_tick,
                    end: range.end_tick,
                });
            }
        }
        Ok(())
    }

    fn check_revision(&self, expected: u64) -> Result<(), JumpError> {
        if self.revision != expected {
            return Err(JumpError::RevisionConflict {
                expected,
                actual: self.revision,
            });
        }
        Ok(())
    }

    fn bump_revision(&mut self) -> Result<(), JumpError> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(JumpError::TickOverflow)?;
        Ok(())
    }

    fn trim_history(&mut self) {
        if self.jump_history.len() > self.max_history {
            let drop_count = self.jump_history.len().saturating_sub(self.max_history);
            self.jump_history.drain(0..drop_count);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_jump_event(
        &mut self,
        direction: JumpDirection,
        trigger: JumpTriggerKind,
        from_tick: u64,
        to_tick: u64,
        skipped_range_id: Option<SkipRangeId>,
        fade_shape: CrossfadeShape,
        zero_cross_offset: Option<usize>,
    ) -> JumpEvent {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let event = JumpEvent {
            sequence,
            direction,
            trigger,
            from_tick,
            to_tick,
            skipped_range_id,
            fade_frames: self.config.fade_frames,
            fade_shape,
            zero_cross_offset,
        };
        self.jump_history.push(event.clone());
        self.trim_history();
        event
    }

    fn build_active_skip_intervals(&self) -> Vec<ActiveSkipInterval> {
        let mut raw = Vec::new();
        for range in self.skip_ranges.values() {
            if range.enabled {
                raw.push(ActiveSkipInterval {
                    start_tick: range.start_tick,
                    end_tick: range.end_tick,
                    primary_id: Some(range.id),
                    from_inverted_locator: false,
                    fade_shape: range.fade_override.unwrap_or(self.config.fade_shape),
                });
            }
        }
        if self.locators.mode() == LocatorMode::SkipRange {
            let (lo, hi) = self.locators.normalized_span();
            raw.push(ActiveSkipInterval {
                start_tick: lo,
                end_tick: hi,
                primary_id: None,
                from_inverted_locator: true,
                fade_shape: self.config.fade_shape,
            });
        }
        raw.sort_by_key(|item| (item.start_tick, item.end_tick));

        let mut merged: Vec<ActiveSkipInterval> = Vec::new();
        for item in raw {
            if let Some(last) = merged.last_mut()
                && item.start_tick <= last.end_tick
            {
                if item.end_tick > last.end_tick {
                    last.end_tick = item.end_tick;
                }
                if last.primary_id.is_none() {
                    last.primary_id = item.primary_id;
                }
                last.from_inverted_locator =
                    last.from_inverted_locator && item.from_inverted_locator;
                continue;
            }
            merged.push(item);
        }
        merged
    }
}

pub fn find_zero_crossing(
    samples: &[f64],
    policy: ZeroCrossPolicy,
    max_window: usize,
) -> Option<ZeroCrossMatch> {
    if samples.is_empty() || policy == ZeroCrossPolicy::Disabled {
        return None;
    }
    let limit = samples.len().min(max_window.max(1));
    if limit == 1 {
        let amp = samples[0].abs();
        return Some(ZeroCrossMatch {
            offset_frames: 0,
            polarity: if samples[0] >= 0.0 { 1 } else { -1 },
            abs_amplitude: amp,
        });
    }

    let mut best_fallback: Option<ZeroCrossMatch> = None;
    for idx in 1..limit {
        let prev = samples[idx - 1];
        let curr = samples[idx];
        let curr_abs = curr.abs();
        let fallback_polarity = if curr >= prev { 1 } else { -1 };
        match best_fallback {
            None => {
                best_fallback = Some(ZeroCrossMatch {
                    offset_frames: idx,
                    polarity: fallback_polarity,
                    abs_amplitude: curr_abs,
                });
            }
            Some(best) if curr_abs < best.abs_amplitude => {
                best_fallback = Some(ZeroCrossMatch {
                    offset_frames: idx,
                    polarity: fallback_polarity,
                    abs_amplitude: curr_abs,
                });
            }
            _ => {}
        }

        let is_rising = prev <= 0.0 && curr >= 0.0 && curr > prev;
        let is_falling = prev >= 0.0 && curr <= 0.0 && curr < prev;

        let matched = match policy {
            ZeroCrossPolicy::Disabled => false,
            ZeroCrossPolicy::NearestWithinWindow => is_rising || is_falling,
            ZeroCrossPolicy::RisingOnly => is_rising,
            ZeroCrossPolicy::FallingOnly => is_falling,
        };

        if matched {
            let polarity = if is_rising { 1 } else { -1 };
            let offset_frames = if prev.abs() <= curr_abs { idx - 1 } else { idx };
            return Some(ZeroCrossMatch {
                offset_frames,
                polarity,
                abs_amplitude: samples[offset_frames].abs(),
            });
        }
    }

    best_fallback
}

pub fn crossfade_gains(shape: CrossfadeShape, progress: f64) -> Result<(f64, f64), JumpError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(JumpError::InvalidGainValue);
    }
    let gains = match shape {
        CrossfadeShape::EqualPower => {
            let angle = progress * (PI * 0.5);
            (angle.cos(), angle.sin())
        }
        CrossfadeShape::Linear => (1.0 - progress, progress),
        CrossfadeShape::RaisedCosine => {
            let cosine = (progress * PI).cos();
            (0.5 * (1.0 + cosine), 0.5 * (1.0 - cosine))
        }
        CrossfadeShape::Hanning => {
            let cosine = (progress * PI).cos();
            let out_sq = (0.5 * (1.0 + cosine)).max(0.0);
            let in_sq = (0.5 * (1.0 - cosine)).max(0.0);
            (out_sq.sqrt(), in_sq.sqrt())
        }
    };
    Ok(gains)
}

pub fn render_click_free_transition(
    outgoing: &[f64],
    incoming: &[f64],
    out: &mut [f64],
    shape: CrossfadeShape,
) -> Result<usize, JumpError> {
    let count = outgoing.len().min(incoming.len()).min(out.len());
    if count == 0 {
        return Err(JumpError::EmptyWaveformWindow);
    }
    let denom = if count > 1 { (count - 1) as f64 } else { 1.0 };
    for idx in 0..count {
        let progress = (idx as f64) / denom;
        let (g_out, g_in) = crossfade_gains(shape, progress)?;
        out[idx] = outgoing[idx] * g_out + incoming[idx] * g_in;
    }
    Ok(count)
}

pub fn estimate_max_step_delta(samples: &[f64]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut max_delta = 0.0_f64;
    for idx in 1..samples.len() {
        let delta = (samples[idx] - samples[idx - 1]).abs();
        if delta > max_delta {
            max_delta = delta;
        }
    }
    max_delta
}

fn fnv_mix_u64(hash: u64, value: u64) -> u64 {
    let mut acc = hash;
    for byte in value.to_le_bytes() {
        acc ^= byte as u64;
        acc = acc.wrapping_mul(FNV_PRIME);
    }
    acc
}

fn compute_plan_digest(
    start_tick: u64,
    block_length_ticks: u64,
    next_cursor_tick: u64,
    segments: &[PlannedSegment],
    jumps: &[JumpEvent],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_mix_u64(hash, start_tick);
    hash = fnv_mix_u64(hash, block_length_ticks);
    hash = fnv_mix_u64(hash, next_cursor_tick);
    hash = fnv_mix_u64(hash, segments.len() as u64);
    for seg in segments {
        hash = fnv_mix_u64(hash, seg.source_start_tick);
        hash = fnv_mix_u64(hash, seg.source_end_tick);
        hash = fnv_mix_u64(hash, seg.output_offset_ticks);
    }
    hash = fnv_mix_u64(hash, jumps.len() as u64);
    for jump in jumps {
        hash = fnv_mix_u64(hash, jump.sequence);
        hash = fnv_mix_u64(hash, jump.from_tick);
        hash = fnv_mix_u64(hash, jump.to_tick);
    }
    hash
}

#[cfg(test)]
mod tests;
