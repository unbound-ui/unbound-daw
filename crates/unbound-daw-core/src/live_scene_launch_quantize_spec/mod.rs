use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeGrid {
    Immediate,
    EighthNote,
    QuarterNote,
    HalfNote,
    OneBar,
    TwoBars,
    FourBars,
    EightBars,
    CustomTicks(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchTimingKind {
    Immediate,
    ExactGrid,
    LateGraceCatchup,
    EarlyGraceSnap,
    NextGridWait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegatoMode {
    Restart,
    ContinuePhase,
    CatchupLate,
    RelativeBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelQueuePolicy {
    ReplacePending,
    CancelMatchingScene,
    KeepEarliest,
    AllowOrdered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    ReplacedByNewTrigger,
    ToggledOff,
    ManualCancel,
    ManualCancelAll,
    SupersededByEarlierLaunch,
    QueueOverflow,
    SceneRemoved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneQuantizeError {
    InvalidTicksPerQuarter,
    InvalidBeatsPerBar,
    InvalidBeatUnit,
    BarDurationNotExact,
    InvalidCustomGridTicks,
    ArithmeticOverflow,
    GraceWindowTooLarge,
    InvalidQueueCapacity,
    InvalidLoopLength,
    LaunchBeforeSceneStart,
    LaunchBeforeRequest,
    QueueFull,
    EarlierLaunchLocked,
}

impl SceneQuantizeError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidTicksPerQuarter => "每四分音符刻度数必须大于零",
            Self::InvalidBeatsPerBar => "每小节拍数必须大于零",
            Self::InvalidBeatUnit => "拍号分母必须为 1、2、4、8、16 或 32",
            Self::BarDurationNotExact => "当前每四分音符刻度数无法被拍号分母整除",
            Self::InvalidCustomGridTicks => "自定义量化网格刻度数必须大于零",
            Self::ArithmeticOverflow => "量化刻度计算发生整数溢出",
            Self::GraceWindowTooLarge => "抢拍宽限窗口不能超过量化网格间隔的一半",
            Self::InvalidQueueCapacity => "场景切换队列容量必须大于零",
            Self::InvalidLoopLength => "场景循环长度刻度数必须大于零",
            Self::LaunchBeforeSceneStart => "场景切换触发刻度不能早于当前场景起始刻度",
            Self::LaunchBeforeRequest => "量化触发刻度不能早于原始请求刻度",
            Self::QueueFull => "场景切换队列已满，无法继续入队",
            Self::EarlierLaunchLocked => "已有更早或同时刻的待切换场景，当前触发被拒绝",
        }
    }
}

impl fmt::Display for SceneQuantizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for SceneQuantizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneLaunchConfig {
    pub global_grid: QuantizeGrid,
    pub scene_override: Option<QuantizeGrid>,
    pub ticks_per_quarter: u64,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub grace_window_ticks: u64,
    pub max_queue_len: usize,
    pub switch_policy: CancelQueuePolicy,
}

impl SceneLaunchConfig {
    pub fn validate(&self) -> Result<(), SceneQuantizeError> {
        let interval = grid_interval_ticks(
            self.effective_grid(),
            self.ticks_per_quarter,
            self.beats_per_bar,
            self.beat_unit,
        )?;
        if interval > 0 && self.grace_window_ticks > interval / 2 {
            return Err(SceneQuantizeError::GraceWindowTooLarge);
        }
        if self.max_queue_len == 0 {
            return Err(SceneQuantizeError::InvalidQueueCapacity);
        }
        Ok(())
    }

    pub fn effective_grid(&self) -> QuantizeGrid {
        effective_grid(self.global_grid, self.scene_override)
    }

    pub fn bar_ticks(&self) -> Result<u64, SceneQuantizeError> {
        compute_bar_ticks(self.ticks_per_quarter, self.beats_per_bar, self.beat_unit)
    }

    pub fn interval_ticks(&self) -> Result<u64, SceneQuantizeError> {
        grid_interval_ticks(
            self.effective_grid(),
            self.ticks_per_quarter,
            self.beats_per_bar,
            self.beat_unit,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchAlignment {
    pub requested_tick: u64,
    pub launch_tick: u64,
    pub interval_ticks: u64,
    pub wait_ticks: u64,
    pub late_catchup_ticks: u64,
    pub within_grace_window: bool,
    pub timing_kind: LaunchTimingKind,
    pub grid: QuantizeGrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoOffsetPlan {
    pub launch_tick: u64,
    pub elapsed_ticks: u64,
    pub active_phase_ticks: u64,
    pub target_start_offset_ticks: u64,
    pub remaining_loop_ticks: u64,
    pub mode: LegatoMode,
    pub digest: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueuedSceneLaunch {
    pub sequence: u64,
    pub scene_id: u32,
    pub requested_tick: u64,
    pub launch_tick: u64,
    pub legato_offset_ticks: u64,
    pub grid: QuantizeGrid,
    pub timing_kind: LaunchTimingKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancelledLaunch {
    pub launch: QueuedSceneLaunch,
    pub reason: CancelReason,
    pub cancelled_at_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnqueueOutcome {
    pub queued: Option<QueuedSceneLaunch>,
    pub cancelled: Vec<CancelledLaunch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneLaunchQueue {
    max_queue_len: usize,
    policy: CancelQueuePolicy,
    next_sequence: u64,
    pending: Vec<QueuedSceneLaunch>,
}

fn fnv1a_update(hash: u64, bytes: &[u8]) -> u64 {
    let mut acc = hash;
    for byte in bytes {
        acc ^= u64::from(*byte);
        acc = acc.wrapping_mul(1_099_511_628_211);
    }
    acc
}

fn fnv1a_base() -> u64 {
    14_695_981_039_346_656_037
}

fn grid_code(grid: QuantizeGrid) -> u8 {
    match grid {
        QuantizeGrid::Immediate => 0,
        QuantizeGrid::EighthNote => 1,
        QuantizeGrid::QuarterNote => 2,
        QuantizeGrid::HalfNote => 3,
        QuantizeGrid::OneBar => 4,
        QuantizeGrid::TwoBars => 5,
        QuantizeGrid::FourBars => 6,
        QuantizeGrid::EightBars => 7,
        QuantizeGrid::CustomTicks(_) => 8,
    }
}

fn timing_code(kind: LaunchTimingKind) -> u8 {
    match kind {
        LaunchTimingKind::Immediate => 0,
        LaunchTimingKind::ExactGrid => 1,
        LaunchTimingKind::LateGraceCatchup => 2,
        LaunchTimingKind::EarlyGraceSnap => 3,
        LaunchTimingKind::NextGridWait => 4,
    }
}

fn legato_code(mode: LegatoMode) -> u8 {
    match mode {
        LegatoMode::Restart => 0,
        LegatoMode::ContinuePhase => 1,
        LegatoMode::CatchupLate => 2,
        LegatoMode::RelativeBar => 3,
    }
}

pub fn effective_grid(
    global_grid: QuantizeGrid,
    scene_override: Option<QuantizeGrid>,
) -> QuantizeGrid {
    match scene_override {
        Some(grid) => grid,
        None => global_grid,
    }
}

pub fn validate_time_signature(
    ticks_per_quarter: u64,
    beats_per_bar: u8,
    beat_unit: u8,
) -> Result<(), SceneQuantizeError> {
    if ticks_per_quarter == 0 {
        return Err(SceneQuantizeError::InvalidTicksPerQuarter);
    }
    if beats_per_bar == 0 {
        return Err(SceneQuantizeError::InvalidBeatsPerBar);
    }
    if !matches!(beat_unit, 1 | 2 | 4 | 8 | 16 | 32) {
        return Err(SceneQuantizeError::InvalidBeatUnit);
    }
    let whole_note_ticks = ticks_per_quarter
        .checked_mul(4)
        .ok_or(SceneQuantizeError::ArithmeticOverflow)?;
    if whole_note_ticks % u64::from(beat_unit) != 0 {
        return Err(SceneQuantizeError::BarDurationNotExact);
    }
    Ok(())
}

pub fn compute_bar_ticks(
    ticks_per_quarter: u64,
    beats_per_bar: u8,
    beat_unit: u8,
) -> Result<u64, SceneQuantizeError> {
    validate_time_signature(ticks_per_quarter, beats_per_bar, beat_unit)?;
    let whole_note_ticks = ticks_per_quarter
        .checked_mul(4)
        .ok_or(SceneQuantizeError::ArithmeticOverflow)?;
    let beat_ticks = whole_note_ticks / u64::from(beat_unit);
    beat_ticks
        .checked_mul(u64::from(beats_per_bar))
        .ok_or(SceneQuantizeError::ArithmeticOverflow)
}

pub fn grid_interval_ticks(
    grid: QuantizeGrid,
    ticks_per_quarter: u64,
    beats_per_bar: u8,
    beat_unit: u8,
) -> Result<u64, SceneQuantizeError> {
    validate_time_signature(ticks_per_quarter, beats_per_bar, beat_unit)?;
    match grid {
        QuantizeGrid::Immediate => Ok(0),
        QuantizeGrid::EighthNote => {
            if ticks_per_quarter % 2 != 0 {
                return Err(SceneQuantizeError::BarDurationNotExact);
            }
            Ok(ticks_per_quarter / 2)
        }
        QuantizeGrid::QuarterNote => Ok(ticks_per_quarter),
        QuantizeGrid::HalfNote => ticks_per_quarter
            .checked_mul(2)
            .ok_or(SceneQuantizeError::ArithmeticOverflow),
        QuantizeGrid::OneBar => compute_bar_ticks(ticks_per_quarter, beats_per_bar, beat_unit),
        QuantizeGrid::TwoBars => compute_bar_ticks(ticks_per_quarter, beats_per_bar, beat_unit)?
            .checked_mul(2)
            .ok_or(SceneQuantizeError::ArithmeticOverflow),
        QuantizeGrid::FourBars => compute_bar_ticks(ticks_per_quarter, beats_per_bar, beat_unit)?
            .checked_mul(4)
            .ok_or(SceneQuantizeError::ArithmeticOverflow),
        QuantizeGrid::EightBars => compute_bar_ticks(ticks_per_quarter, beats_per_bar, beat_unit)?
            .checked_mul(8)
            .ok_or(SceneQuantizeError::ArithmeticOverflow),
        QuantizeGrid::CustomTicks(ticks) => {
            if ticks == 0 {
                return Err(SceneQuantizeError::InvalidCustomGridTicks);
            }
            Ok(ticks)
        }
    }
}

pub fn align_launch_tick(
    requested_tick: u64,
    grid: QuantizeGrid,
    interval_ticks: u64,
    grace_window_ticks: u64,
) -> Result<LaunchAlignment, SceneQuantizeError> {
    if matches!(grid, QuantizeGrid::Immediate) || interval_ticks == 0 {
        return Ok(LaunchAlignment {
            requested_tick,
            launch_tick: requested_tick,
            interval_ticks: 0,
            wait_ticks: 0,
            late_catchup_ticks: 0,
            within_grace_window: false,
            timing_kind: LaunchTimingKind::Immediate,
            grid: QuantizeGrid::Immediate,
        });
    }
    if grace_window_ticks > interval_ticks / 2 {
        return Err(SceneQuantizeError::GraceWindowTooLarge);
    }
    let rem = requested_tick % interval_ticks;
    if rem == 0 {
        return Ok(LaunchAlignment {
            requested_tick,
            launch_tick: requested_tick,
            interval_ticks,
            wait_ticks: 0,
            late_catchup_ticks: 0,
            within_grace_window: false,
            timing_kind: LaunchTimingKind::ExactGrid,
            grid,
        });
    }
    if rem <= grace_window_ticks {
        return Ok(LaunchAlignment {
            requested_tick,
            launch_tick: requested_tick,
            interval_ticks,
            wait_ticks: 0,
            late_catchup_ticks: rem,
            within_grace_window: true,
            timing_kind: LaunchTimingKind::LateGraceCatchup,
            grid,
        });
    }
    let distance_to_next = interval_ticks - rem;
    let launch_tick = requested_tick
        .checked_add(distance_to_next)
        .ok_or(SceneQuantizeError::ArithmeticOverflow)?;
    let (within_grace_window, timing_kind) = if distance_to_next <= grace_window_ticks {
        (true, LaunchTimingKind::EarlyGraceSnap)
    } else {
        (false, LaunchTimingKind::NextGridWait)
    };
    Ok(LaunchAlignment {
        requested_tick,
        launch_tick,
        interval_ticks,
        wait_ticks: distance_to_next,
        late_catchup_ticks: 0,
        within_grace_window,
        timing_kind,
        grid,
    })
}

pub fn align_with_config(
    requested_tick: u64,
    config: &SceneLaunchConfig,
) -> Result<LaunchAlignment, SceneQuantizeError> {
    config.validate()?;
    let grid = config.effective_grid();
    let interval_ticks = grid_interval_ticks(
        grid,
        config.ticks_per_quarter,
        config.beats_per_bar,
        config.beat_unit,
    )?;
    align_launch_tick(
        requested_tick,
        grid,
        interval_ticks,
        config.grace_window_ticks,
    )
}

pub fn compute_legato_offset(
    current_scene_start_tick: u64,
    current_scene_loop_len_ticks: u64,
    target_scene_loop_len_ticks: u64,
    bar_ticks: u64,
    launch_tick: u64,
    late_catchup_ticks: u64,
    mode: LegatoMode,
) -> Result<LegatoOffsetPlan, SceneQuantizeError> {
    if current_scene_loop_len_ticks == 0 || target_scene_loop_len_ticks == 0 {
        return Err(SceneQuantizeError::InvalidLoopLength);
    }
    if matches!(mode, LegatoMode::RelativeBar) && bar_ticks == 0 {
        return Err(SceneQuantizeError::InvalidLoopLength);
    }
    if launch_tick < current_scene_start_tick {
        return Err(SceneQuantizeError::LaunchBeforeSceneStart);
    }
    let elapsed_ticks = launch_tick - current_scene_start_tick;
    let active_phase_ticks = elapsed_ticks % current_scene_loop_len_ticks;
    let target_start_offset_ticks = match mode {
        LegatoMode::Restart => 0,
        LegatoMode::ContinuePhase => active_phase_ticks % target_scene_loop_len_ticks,
        LegatoMode::CatchupLate => {
            active_phase_ticks
                .checked_add(late_catchup_ticks)
                .ok_or(SceneQuantizeError::ArithmeticOverflow)?
                % target_scene_loop_len_ticks
        }
        LegatoMode::RelativeBar => (elapsed_ticks % bar_ticks) % target_scene_loop_len_ticks,
    };
    let remaining_loop_ticks = target_scene_loop_len_ticks - target_start_offset_ticks;
    let mut hash = fnv1a_base();
    hash = fnv1a_update(hash, &launch_tick.to_le_bytes());
    hash = fnv1a_update(hash, &elapsed_ticks.to_le_bytes());
    hash = fnv1a_update(hash, &active_phase_ticks.to_le_bytes());
    hash = fnv1a_update(hash, &target_start_offset_ticks.to_le_bytes());
    hash = fnv1a_update(hash, &remaining_loop_ticks.to_le_bytes());
    hash = fnv1a_update(hash, &[legato_code(mode)]);
    Ok(LegatoOffsetPlan {
        launch_tick,
        elapsed_ticks,
        active_phase_ticks,
        target_start_offset_ticks,
        remaining_loop_ticks,
        mode,
        digest: hash,
    })
}

impl SceneLaunchQueue {
    pub fn new(
        max_queue_len: usize,
        policy: CancelQueuePolicy,
    ) -> Result<Self, SceneQuantizeError> {
        if max_queue_len == 0 {
            return Err(SceneQuantizeError::InvalidQueueCapacity);
        }
        Ok(Self {
            max_queue_len,
            policy,
            next_sequence: 1,
            pending: Vec::new(),
        })
    }

    pub fn max_queue_len(&self) -> usize {
        self.max_queue_len
    }

    pub fn policy(&self) -> CancelQueuePolicy {
        self.policy
    }

    pub fn pending(&self) -> &[QueuedSceneLaunch] {
        &self.pending
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn enqueue(
        &mut self,
        scene_id: u32,
        alignment: LaunchAlignment,
        legato_offset_ticks: u64,
    ) -> Result<EnqueueOutcome, SceneQuantizeError> {
        if alignment.launch_tick < alignment.requested_tick {
            return Err(SceneQuantizeError::LaunchBeforeRequest);
        }
        let mut cancelled = Vec::new();
        match self.policy {
            CancelQueuePolicy::ReplacePending => {
                for item in self.pending.drain(..) {
                    cancelled.push(CancelledLaunch {
                        launch: item,
                        reason: CancelReason::ReplacedByNewTrigger,
                        cancelled_at_tick: alignment.requested_tick,
                    });
                }
            }
            CancelQueuePolicy::CancelMatchingScene => {
                if let Some(pos) = self
                    .pending
                    .iter()
                    .position(|item| item.scene_id == scene_id)
                {
                    let removed = self.pending.remove(pos);
                    cancelled.push(CancelledLaunch {
                        launch: removed,
                        reason: CancelReason::ToggledOff,
                        cancelled_at_tick: alignment.requested_tick,
                    });
                    return Ok(EnqueueOutcome {
                        queued: None,
                        cancelled,
                    });
                }
                if self.pending.len() >= self.max_queue_len {
                    return Err(SceneQuantizeError::QueueFull);
                }
            }
            CancelQueuePolicy::KeepEarliest => {
                if let Some(earliest) = self.pending.first() {
                    if alignment.launch_tick >= earliest.launch_tick {
                        return Err(SceneQuantizeError::EarlierLaunchLocked);
                    }
                    for item in self.pending.drain(..) {
                        cancelled.push(CancelledLaunch {
                            launch: item,
                            reason: CancelReason::SupersededByEarlierLaunch,
                            cancelled_at_tick: alignment.requested_tick,
                        });
                    }
                }
            }
            CancelQueuePolicy::AllowOrdered => {
                if self.pending.len() >= self.max_queue_len {
                    let dropped = self.pending.remove(0);
                    cancelled.push(CancelledLaunch {
                        launch: dropped,
                        reason: CancelReason::QueueOverflow,
                        cancelled_at_tick: alignment.requested_tick,
                    });
                }
            }
        }
        let sequence = self.next_sequence;
        self.next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or(SceneQuantizeError::ArithmeticOverflow)?;
        let entry = QueuedSceneLaunch {
            sequence,
            scene_id,
            requested_tick: alignment.requested_tick,
            launch_tick: alignment.launch_tick,
            legato_offset_ticks,
            grid: alignment.grid,
            timing_kind: alignment.timing_kind,
        };
        self.pending.push(entry);
        self.pending
            .sort_by_key(|item| (item.launch_tick, item.sequence));
        Ok(EnqueueOutcome {
            queued: Some(entry),
            cancelled,
        })
    }

    pub fn cancel_scene(&mut self, scene_id: u32, cancelled_at_tick: u64) -> Vec<CancelledLaunch> {
        let mut kept = Vec::with_capacity(self.pending.len());
        let mut cancelled = Vec::new();
        for item in self.pending.drain(..) {
            if item.scene_id == scene_id {
                cancelled.push(CancelledLaunch {
                    launch: item,
                    reason: CancelReason::ManualCancel,
                    cancelled_at_tick,
                });
            } else {
                kept.push(item);
            }
        }
        self.pending = kept;
        cancelled
    }

    pub fn remove_scene(&mut self, scene_id: u32, cancelled_at_tick: u64) -> Vec<CancelledLaunch> {
        let mut kept = Vec::with_capacity(self.pending.len());
        let mut cancelled = Vec::new();
        for item in self.pending.drain(..) {
            if item.scene_id == scene_id {
                cancelled.push(CancelledLaunch {
                    launch: item,
                    reason: CancelReason::SceneRemoved,
                    cancelled_at_tick,
                });
            } else {
                kept.push(item);
            }
        }
        self.pending = kept;
        cancelled
    }

    pub fn cancel_all(&mut self, cancelled_at_tick: u64) -> Vec<CancelledLaunch> {
        self.pending
            .drain(..)
            .map(|launch| CancelledLaunch {
                launch,
                reason: CancelReason::ManualCancelAll,
                cancelled_at_tick,
            })
            .collect()
    }

    pub fn poll_due(&mut self, current_tick: u64) -> Vec<QueuedSceneLaunch> {
        let mut due = Vec::new();
        let mut kept = Vec::with_capacity(self.pending.len());
        for item in self.pending.drain(..) {
            if item.launch_tick <= current_tick {
                due.push(item);
            } else {
                kept.push(item);
            }
        }
        self.pending = kept;
        due
    }

    pub fn digest(&self) -> u64 {
        let mut hash = fnv1a_base();
        for item in &self.pending {
            hash = fnv1a_update(hash, &item.sequence.to_le_bytes());
            hash = fnv1a_update(hash, &item.scene_id.to_le_bytes());
            hash = fnv1a_update(hash, &item.requested_tick.to_le_bytes());
            hash = fnv1a_update(hash, &item.launch_tick.to_le_bytes());
            hash = fnv1a_update(hash, &item.legato_offset_ticks.to_le_bytes());
            hash = fnv1a_update(hash, &[grid_code(item.grid)]);
            hash = fnv1a_update(hash, &[timing_code(item.timing_kind)]);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
