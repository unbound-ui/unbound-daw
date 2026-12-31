use std::fmt;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_CROSSFADE_MS: f64 = 2.0;
pub const DEFAULT_CROSSFADE_MS: f64 = 10.0;
pub const MAX_CROSSFADE_MS: f64 = 50.0;
pub const DEFAULT_MAX_OVERLAP_RATIO: f64 = 0.5;
pub const MAX_LOOP_PASSES: u32 = 128;
pub const MAX_SPLIT_POINTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PunchMode {
    Manual,
    AutoRange,
    QuickPunch,
}

impl PunchMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Manual => "手动穿插",
            Self::AutoRange => "自动区间穿插",
            Self::QuickPunch => "实时快速穿插",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PunchPhase {
    Idle,
    PreRolling,
    ArmedWaiting,
    Recording,
    PostRolling,
    Committing,
    Committed,
    RolledBack,
}

impl PunchPhase {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::PreRolling => "预滚中",
            Self::ArmedWaiting => "待命等待穿入",
            Self::Recording => "穿插录音中",
            Self::PostRolling => "后滚中",
            Self::Committing => "提交中",
            Self::Committed => "已提交",
            Self::RolledBack => "已安全回滚",
        }
    }

    pub const fn is_active(self) -> bool {
        matches!(
            self,
            Self::PreRolling
                | Self::ArmedWaiting
                | Self::Recording
                | Self::PostRolling
                | Self::Committing
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    SCurve,
}

impl CrossfadeCurve {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率曲线",
            Self::Linear => "线性曲线",
            Self::SCurve => "平滑曲线",
        }
    }

    pub fn gain_pair(self, progress: f64) -> (f64, f64) {
        let clamped = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::EqualPower => {
                let angle = clamped * std::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::Linear => (1.0 - clamped, clamped),
            Self::SCurve => {
                let shaped = clamped * clamped * (3.0 - 2.0 * clamped);
                (1.0 - shaped, shaped)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AbortReason {
    UserCancelled,
    AudioDeviceUnderrun,
    DiskWriteFailed,
    ClockDriftExceeded,
    InternalInvariantFault,
}

impl AbortReason {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::UserCancelled => "用户主动中止",
            Self::AudioDeviceUnderrun => "音频设备欠载",
            Self::DiskWriteFailed => "磁盘写入失败",
            Self::ClockDriftExceeded => "时钟漂移超限",
            Self::InternalInvariantFault => "内部不变量异常",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PunchError {
    InvalidSampleRate,
    EmptyTimeline,
    InvalidPunchRange,
    PunchOutBeyondTimeline,
    PreRollUnderflow,
    PostRollOverflow,
    PostRollBeyondTimeline,
    ModeSwitchWhileActive,
    InvalidStartFrame,
    InvalidPhaseTransition,
    NonMonotonicFrame,
    InvalidManualPunchFrame,
    EmptyTakeRange,
    InvalidLoopRange,
    InvalidPassCount,
    TooManySplitPoints,
    SplitPointOutOfRange,
    SplitPointNotAscending,
    TakeSliceTooShort,
    InvalidCrossfadeDuration,
    InvalidOverlapRatio,
    EmptySegmentLength,
    InsufficientHandles,
    ZeroCrossfadeBudget,
    MissingRollbackSnapshot,
    NotInActiveSession,
}

impl PunchError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 至 384000 赫兹）",
            Self::EmptyTimeline => "时间线总长度必须大于零帧",
            Self::InvalidPunchRange => "穿入点必须严格早于穿出点",
            Self::PunchOutBeyondTimeline => "穿出点超出时间线总长度",
            Self::PreRollUnderflow => "预滚时长超出穿入点之前的可用空间，发生负向下溢",
            Self::PostRollOverflow => "后滚结束位置发生正向数值溢出",
            Self::PostRollBeyondTimeline => "后滚结束位置超出时间线总长度",
            Self::ModeSwitchWhileActive => "录音或预后滚进行期间禁止切换穿插模式",
            Self::InvalidStartFrame => "启动帧必须不晚于穿入点",
            Self::InvalidPhaseTransition => "当前状态不允许执行所请求的转移操作",
            Self::NonMonotonicFrame => "时间线帧位置必须单调不减",
            Self::InvalidManualPunchFrame => "手动穿入或穿出帧位置超出合法边界",
            Self::EmptyTakeRange => "录音片段结束帧必须严格大于起始帧",
            Self::InvalidLoopRange => "循环录音起始帧必须严格小于结束帧",
            Self::InvalidPassCount => "循环录音叠录遍数必须在 1 至 128 之间",
            Self::TooManySplitPoints => "循环切分点数量超出上限（最多 256 个）",
            Self::SplitPointOutOfRange => "循环切分点必须严格位于循环区间内部",
            Self::SplitPointNotAscending => "循环切分点必须严格递增且不得重复",
            Self::TakeSliceTooShort => "切分后的片段长度低于最小允许帧数",
            Self::InvalidCrossfadeDuration => "交叉淡化时长必须为有限值且位于 2 至 50 毫秒之间",
            Self::InvalidOverlapRatio => "交叉淡化最大重叠比例必须为有限值且位于 0 到 0.5 之间",
            Self::EmptySegmentLength => "相邻片段长度必须大于零帧",
            Self::InsufficientHandles => "素材余量不足以支撑请求的交叉淡化重叠窗",
            Self::ZeroCrossfadeBudget => "计算得到的交叉淡化重叠窗预算为零帧",
            Self::MissingRollbackSnapshot => "缺少可用于回滚的起始快照",
            Self::NotInActiveSession => "当前无进行中的穿插录音会话可中止",
        }
    }
}

impl fmt::Display for PunchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message_zh())
    }
}

impl std::error::Error for PunchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchWindow {
    pub sample_rate_hz: u32,
    pub timeline_end_frames: u64,
    pub punch_in_frame: u64,
    pub punch_out_frame: u64,
    pub pre_roll_frames: u64,
    pub post_roll_frames: u64,
}

impl PunchWindow {
    pub fn validate(&self) -> Result<ValidatedPunchWindow, PunchError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(PunchError::InvalidSampleRate);
        }
        if self.timeline_end_frames == 0 {
            return Err(PunchError::EmptyTimeline);
        }
        if self.punch_in_frame >= self.punch_out_frame {
            return Err(PunchError::InvalidPunchRange);
        }
        if self.punch_out_frame > self.timeline_end_frames {
            return Err(PunchError::PunchOutBeyondTimeline);
        }
        let pre_roll_start_frame = self
            .punch_in_frame
            .checked_sub(self.pre_roll_frames)
            .ok_or(PunchError::PreRollUnderflow)?;
        let post_roll_end_frame = self
            .punch_out_frame
            .checked_add(self.post_roll_frames)
            .ok_or(PunchError::PostRollOverflow)?;
        if post_roll_end_frame > self.timeline_end_frames {
            return Err(PunchError::PostRollBeyondTimeline);
        }
        Ok(ValidatedPunchWindow {
            spec: *self,
            pre_roll_start_frame,
            post_roll_end_frame,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedPunchWindow {
    spec: PunchWindow,
    pre_roll_start_frame: u64,
    post_roll_end_frame: u64,
}

impl ValidatedPunchWindow {
    pub const fn spec(&self) -> &PunchWindow {
        &self.spec
    }

    pub const fn pre_roll_start_frame(&self) -> u64 {
        self.pre_roll_start_frame
    }

    pub const fn post_roll_end_frame(&self) -> u64 {
        self.post_roll_end_frame
    }

    pub const fn punch_duration_frames(&self) -> u64 {
        self.spec.punch_out_frame - self.spec.punch_in_frame
    }

    pub const fn total_armed_span_frames(&self) -> u64 {
        self.post_roll_end_frame - self.pre_roll_start_frame
    }

    pub const fn is_in_pre_roll(&self, frame: u64) -> bool {
        frame >= self.pre_roll_start_frame && frame < self.spec.punch_in_frame
    }

    pub const fn is_in_punch_zone(&self, frame: u64) -> bool {
        frame >= self.spec.punch_in_frame && frame < self.spec.punch_out_frame
    }

    pub const fn is_in_post_roll(&self, frame: u64) -> bool {
        frame >= self.spec.punch_out_frame && frame < self.post_roll_end_frame
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopTakeSpec {
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub pass_count: u32,
    pub min_take_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeSlice {
    pub take_id: u64,
    pub pass_index: u32,
    pub start_frame: u64,
    pub end_frame: u64,
    pub is_complete_pass: bool,
}

impl TakeSlice {
    pub const fn duration_frames(&self) -> u64 {
        self.end_frame - self.start_frame
    }
}

pub fn validate_loop_take_splits(
    spec: &LoopTakeSpec,
    split_frames: &[u64],
) -> Result<Vec<TakeSlice>, PunchError> {
    if spec.loop_start_frame >= spec.loop_end_frame {
        return Err(PunchError::InvalidLoopRange);
    }
    if spec.pass_count == 0 || spec.pass_count > MAX_LOOP_PASSES {
        return Err(PunchError::InvalidPassCount);
    }
    if split_frames.len() > MAX_SPLIT_POINTS {
        return Err(PunchError::TooManySplitPoints);
    }

    let mut previous = spec.loop_start_frame;
    for &split in split_frames {
        if split <= spec.loop_start_frame || split >= spec.loop_end_frame {
            return Err(PunchError::SplitPointOutOfRange);
        }
        if split <= previous {
            return Err(PunchError::SplitPointNotAscending);
        }
        previous = split;
    }

    let seg_count = split_frames.len() + 1;
    let is_complete_pass = split_frames.is_empty();
    let mut slices = Vec::with_capacity(seg_count.saturating_mul(spec.pass_count as usize));
    let mut take_id = 1_u64;

    for pass_index in 0..spec.pass_count {
        let mut cursor = spec.loop_start_frame;
        for &split in split_frames {
            let duration = split - cursor;
            if duration < spec.min_take_frames {
                return Err(PunchError::TakeSliceTooShort);
            }
            slices.push(TakeSlice {
                take_id,
                pass_index,
                start_frame: cursor,
                end_frame: split,
                is_complete_pass,
            });
            take_id += 1;
            cursor = split;
        }
        let tail_duration = spec.loop_end_frame - cursor;
        if tail_duration < spec.min_take_frames {
            return Err(PunchError::TakeSliceTooShort);
        }
        slices.push(TakeSlice {
            take_id,
            pass_index,
            start_frame: cursor,
            end_frame: spec.loop_end_frame,
            is_complete_pass,
        });
        take_id += 1;
    }

    Ok(slices)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeBudgetConfig {
    pub sample_rate_hz: u32,
    pub requested_ms: f64,
    pub max_overlap_ratio: f64,
    pub left_len_frames: u64,
    pub right_len_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub curve: CrossfadeCurve,
    pub strict_handles: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeWindowPlan {
    pub requested_frames: u64,
    pub allocated_frames: u64,
    pub half_left_frames: u64,
    pub half_right_frames: u64,
    pub clamped_by_segment: bool,
    pub clamped_by_handle: bool,
    pub curve: CrossfadeCurve,
}

pub fn compute_crossfade_budget(
    config: &CrossfadeBudgetConfig,
) -> Result<CrossfadeWindowPlan, PunchError> {
    if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(PunchError::InvalidSampleRate);
    }
    if !config.requested_ms.is_finite()
        || config.requested_ms < MIN_CROSSFADE_MS
        || config.requested_ms > MAX_CROSSFADE_MS
    {
        return Err(PunchError::InvalidCrossfadeDuration);
    }
    if !config.max_overlap_ratio.is_finite()
        || config.max_overlap_ratio <= 0.0
        || config.max_overlap_ratio > DEFAULT_MAX_OVERLAP_RATIO
    {
        return Err(PunchError::InvalidOverlapRatio);
    }
    if config.left_len_frames == 0 || config.right_len_frames == 0 {
        return Err(PunchError::EmptySegmentLength);
    }

    let raw_requested = (config.requested_ms * (config.sample_rate_hz as f64) / 1000.0).round();
    let requested_frames = (raw_requested.max(1.0)) as u64;
    let shortest_seg = config.left_len_frames.min(config.right_len_frames);
    let seg_cap = ((shortest_seg as f64) * config.max_overlap_ratio).floor() as u64;
    let handle_cap = config
        .pre_handle_frames
        .saturating_add(config.post_handle_frames);

    if config.strict_handles && handle_cap < requested_frames {
        return Err(PunchError::InsufficientHandles);
    }

    let clamped_by_segment = requested_frames > seg_cap;
    let after_seg = requested_frames.min(seg_cap);
    let clamped_by_handle = after_seg > handle_cap;
    let allocated_frames = after_seg.min(handle_cap);

    if allocated_frames == 0 {
        return Err(PunchError::ZeroCrossfadeBudget);
    }

    let ideal_left = allocated_frames / 2;
    let half_left_frames = ideal_left.min(config.pre_handle_frames);
    let remaining = allocated_frames - half_left_frames;
    let half_right_frames = remaining.min(config.post_handle_frames);
    let leftover = allocated_frames - half_left_frames - half_right_frames;
    let final_left = half_left_frames + leftover;

    Ok(CrossfadeWindowPlan {
        requested_frames,
        allocated_frames,
        half_left_frames: final_left,
        half_right_frames,
        clamped_by_segment,
        clamped_by_handle,
        curve: config.curve,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedTake {
    pub take_id: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub mode: PunchMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollbackSnapshot {
    pub revision: u64,
    pub committed_take_count: usize,
    pub checksum: u64,
    pub mode: PunchMode,
    pub window: ValidatedPunchWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollbackReport {
    pub reason: AbortReason,
    pub restored_revision: u64,
    pub discarded_provisional_takes: usize,
    pub restored_checksum: u64,
    pub checksum_matched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchMachine {
    mode: PunchMode,
    phase: PunchPhase,
    window: ValidatedPunchWindow,
    revision: u64,
    last_frame: u64,
    active_take_start: Option<u64>,
    next_take_id: u64,
    committed_takes: Vec<RecordedTake>,
    provisional_takes: Vec<RecordedTake>,
    rollback_snapshot: Option<RollbackSnapshot>,
    abort_count: u64,
}

impl PunchMachine {
    pub fn new(mode: PunchMode, window: PunchWindow) -> Result<Self, PunchError> {
        let validated = window.validate()?;
        Ok(Self {
            mode,
            phase: PunchPhase::Idle,
            window: validated,
            revision: 0,
            last_frame: 0,
            active_take_start: None,
            next_take_id: 1,
            committed_takes: Vec::new(),
            provisional_takes: Vec::new(),
            rollback_snapshot: None,
            abort_count: 0,
        })
    }

    pub const fn mode(&self) -> PunchMode {
        self.mode
    }

    pub const fn phase(&self) -> PunchPhase {
        self.phase
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub const fn window(&self) -> &ValidatedPunchWindow {
        &self.window
    }

    pub fn committed_takes(&self) -> &[RecordedTake] {
        &self.committed_takes
    }

    pub fn provisional_takes(&self) -> &[RecordedTake] {
        &self.provisional_takes
    }

    pub const fn abort_count(&self) -> u64 {
        self.abort_count
    }

    pub fn state_checksum(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mix = |acc: &mut u64, value: u64| {
            *acc ^= value;
            *acc = acc.wrapping_mul(0x0100_0000_01b3_u64);
        };
        mix(&mut hash, self.revision);
        mix(&mut hash, self.mode as u64);
        mix(&mut hash, self.window.spec().punch_in_frame);
        mix(&mut hash, self.window.spec().punch_out_frame);
        mix(&mut hash, self.committed_takes.len() as u64);
        for take in &self.committed_takes {
            mix(&mut hash, take.take_id);
            mix(&mut hash, take.start_frame);
            mix(&mut hash, take.end_frame);
            mix(&mut hash, take.mode as u64);
        }
        hash
    }

    pub fn set_mode(&mut self, next_mode: PunchMode) -> Result<(), PunchError> {
        if self.phase.is_active() {
            return Err(PunchError::ModeSwitchWhileActive);
        }
        self.mode = next_mode;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn arm(&mut self, start_frame: u64) -> Result<PunchPhase, PunchError> {
        if self.phase != PunchPhase::Idle {
            return Err(PunchError::InvalidPhaseTransition);
        }
        if start_frame > self.window.spec().punch_in_frame {
            return Err(PunchError::InvalidStartFrame);
        }
        let snapshot = RollbackSnapshot {
            revision: self.revision,
            committed_take_count: self.committed_takes.len(),
            checksum: self.state_checksum(),
            mode: self.mode,
            window: self.window,
        };
        self.rollback_snapshot = Some(snapshot);
        self.last_frame = start_frame;
        self.provisional_takes.clear();
        self.active_take_start = None;
        self.phase = if self.window.spec().pre_roll_frames > 0
            && start_frame < self.window.spec().punch_in_frame
        {
            PunchPhase::PreRolling
        } else {
            PunchPhase::ArmedWaiting
        };
        Ok(self.phase)
    }

    pub fn advance_to(&mut self, frame: u64) -> Result<PunchPhase, PunchError> {
        if !self.phase.is_active() {
            return Err(PunchError::InvalidPhaseTransition);
        }
        if frame < self.last_frame {
            return Err(PunchError::NonMonotonicFrame);
        }
        self.last_frame = frame;
        let spec = *self.window.spec();

        match self.phase {
            PunchPhase::PreRolling => {
                if frame >= spec.punch_in_frame {
                    if self.mode == PunchMode::AutoRange {
                        self.phase = PunchPhase::Recording;
                        self.active_take_start = Some(spec.punch_in_frame);
                    } else {
                        self.phase = PunchPhase::ArmedWaiting;
                    }
                }
            }
            PunchPhase::ArmedWaiting => {
                if self.mode == PunchMode::AutoRange && frame >= spec.punch_in_frame {
                    if frame < spec.punch_out_frame {
                        self.phase = PunchPhase::Recording;
                        self.active_take_start = Some(spec.punch_in_frame);
                    } else {
                        self.finalize_provisional_take(spec.punch_in_frame, spec.punch_out_frame)?;
                        self.phase = if spec.post_roll_frames > 0 {
                            PunchPhase::PostRolling
                        } else {
                            PunchPhase::Committing
                        };
                    }
                }
            }
            PunchPhase::Recording => {
                if self.mode == PunchMode::AutoRange && frame >= spec.punch_out_frame {
                    let take_start = self.active_take_start.unwrap_or(spec.punch_in_frame);
                    self.finalize_provisional_take(take_start, spec.punch_out_frame)?;
                    self.phase = if spec.post_roll_frames > 0 {
                        PunchPhase::PostRolling
                    } else {
                        PunchPhase::Committing
                    };
                }
            }
            PunchPhase::PostRolling => {
                if frame >= self.window.post_roll_end_frame() {
                    self.phase = PunchPhase::Committing;
                }
            }
            PunchPhase::Idle
            | PunchPhase::Committing
            | PunchPhase::Committed
            | PunchPhase::RolledBack => {
                return Err(PunchError::InvalidPhaseTransition);
            }
        }
        Ok(self.phase)
    }

    pub fn manual_punch_in(&mut self, frame: u64) -> Result<PunchPhase, PunchError> {
        if self.mode == PunchMode::AutoRange {
            return Err(PunchError::InvalidPhaseTransition);
        }
        if !matches!(
            self.phase,
            PunchPhase::PreRolling | PunchPhase::ArmedWaiting
        ) {
            return Err(PunchError::InvalidPhaseTransition);
        }
        if frame < self.last_frame || frame >= self.window.spec().timeline_end_frames {
            return Err(PunchError::InvalidManualPunchFrame);
        }
        self.last_frame = frame;
        self.active_take_start = Some(frame);
        self.phase = PunchPhase::Recording;
        Ok(self.phase)
    }

    pub fn manual_punch_out(&mut self, frame: u64) -> Result<PunchPhase, PunchError> {
        if self.phase != PunchPhase::Recording {
            return Err(PunchError::InvalidPhaseTransition);
        }
        let start = self
            .active_take_start
            .ok_or(PunchError::InvalidPhaseTransition)?;
        if frame <= start || frame > self.window.spec().timeline_end_frames {
            return Err(PunchError::InvalidManualPunchFrame);
        }
        self.last_frame = frame;
        self.finalize_provisional_take(start, frame)?;
        self.phase = if self.window.spec().post_roll_frames > 0 {
            PunchPhase::PostRolling
        } else {
            PunchPhase::Committing
        };
        Ok(self.phase)
    }

    pub fn commit(&mut self) -> Result<usize, PunchError> {
        if self.phase != PunchPhase::Committing {
            return Err(PunchError::InvalidPhaseTransition);
        }
        let committed_now = self.provisional_takes.len();
        self.committed_takes.append(&mut self.provisional_takes);
        self.rollback_snapshot = None;
        self.active_take_start = None;
        self.revision = self.revision.saturating_add(1);
        self.phase = PunchPhase::Committed;
        Ok(committed_now)
    }

    pub fn abort(&mut self, reason: AbortReason) -> Result<RollbackReport, PunchError> {
        if !self.phase.is_active() {
            return Err(PunchError::NotInActiveSession);
        }
        let snapshot = self
            .rollback_snapshot
            .take()
            .ok_or(PunchError::MissingRollbackSnapshot)?;
        let discarded = self.provisional_takes.len();
        self.provisional_takes.clear();
        self.active_take_start = None;
        self.committed_takes.truncate(snapshot.committed_take_count);
        self.mode = snapshot.mode;
        self.window = snapshot.window;
        self.revision = snapshot.revision;
        self.abort_count = self.abort_count.saturating_add(1);
        self.phase = PunchPhase::RolledBack;
        let restored_checksum = self.state_checksum();
        Ok(RollbackReport {
            reason,
            restored_revision: self.revision,
            discarded_provisional_takes: discarded,
            restored_checksum,
            checksum_matched: restored_checksum == snapshot.checksum,
        })
    }

    pub fn reset(&mut self) -> Result<(), PunchError> {
        if self.phase.is_active() {
            return Err(PunchError::InvalidPhaseTransition);
        }
        self.active_take_start = None;
        self.rollback_snapshot = None;
        self.provisional_takes.clear();
        self.phase = PunchPhase::Idle;
        Ok(())
    }

    fn finalize_provisional_take(
        &mut self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<(), PunchError> {
        if end_frame <= start_frame {
            return Err(PunchError::EmptyTakeRange);
        }
        let take_id = self.next_take_id;
        self.next_take_id = self.next_take_id.saturating_add(1);
        self.provisional_takes.push(RecordedTake {
            take_id,
            start_frame,
            end_frame,
            mode: self.mode,
        });
        self.active_take_start = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
