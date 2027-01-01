use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DMX_MIN_CHANNEL: u16 = 1;
const DMX_MAX_CHANNEL: u16 = 512;
const DMX_MAX_UNIVERSE: u16 = 63;
const PERMILLE_MAX: u16 = 1000;
const MIN_BPM_HUNDREDTHS: u32 = 1000;
const MAX_BPM_HUNDREDTHS: u32 = 99_900;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DmxAddress {
    pub universe: u16,
    pub channel: u16,
}

impl DmxAddress {
    pub fn new(universe: u16, channel: u16) -> Result<Self, DmxCueSpecError> {
        if universe > DMX_MAX_UNIVERSE {
            return Err(DmxCueSpecError::InvalidUniverse { universe });
        }
        if !(DMX_MIN_CHANNEL..=DMX_MAX_CHANNEL).contains(&channel) {
            return Err(DmxCueSpecError::InvalidChannel { channel });
        }
        Ok(Self { universe, channel })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMergePolicy {
    Htp,
    Ltp,
}

impl ChannelMergePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Htp => "HTP最高优先",
            Self::Ltp => "LTP最新优先",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ChannelTarget {
    pub address: DmxAddress,
    pub value: u8,
    pub policy: ChannelMergePolicy,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
}

impl TimecodeFrameRate {
    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30 => 30,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps24 => "24帧每秒",
            Self::Fps25 => "25帧每秒",
            Self::Fps2997Drop => "29.97丢帧",
            Self::Fps30 => "30帧每秒",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: TimecodeFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: TimecodeFrameRate,
    ) -> Result<Self, DmxCueSpecError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), DmxCueSpecError> {
        if self.hours > 23 {
            return Err(DmxCueSpecError::InvalidTimecode {
                reason: format!("小时字段越界：{}，允许范围为0至23", self.hours),
            });
        }
        if self.minutes > 59 {
            return Err(DmxCueSpecError::InvalidTimecode {
                reason: format!("分钟字段越界：{}，允许范围为0至59", self.minutes),
            });
        }
        if self.seconds > 59 {
            return Err(DmxCueSpecError::InvalidTimecode {
                reason: format!("秒字段越界：{}，允许范围为0至59", self.seconds),
            });
        }
        let limit = self.rate.nominal_fps();
        if self.frames >= limit {
            return Err(DmxCueSpecError::InvalidTimecode {
                reason: format!(
                    "帧字段越界：{}，当前帧率{}允许范围为0至{}",
                    self.frames,
                    self.rate.label_zh(),
                    limit.saturating_sub(1)
                ),
            });
        }
        if self.rate == TimecodeFrameRate::Fps2997Drop
            && self.seconds == 0
            && self.minutes % 10 != 0
            && self.frames < 2
        {
            return Err(DmxCueSpecError::InvalidTimecode {
                reason: format!(
                    "29.97丢帧格式在非整十分钟的第00秒禁止出现第{}帧",
                    self.frames
                ),
            });
        }
        Ok(())
    }

    pub fn to_total_ms(&self) -> Result<u64, DmxCueSpecError> {
        self.validate()?;
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let total_seconds = total_minutes * 60 + u64::from(self.seconds);
        let nominal = u64::from(self.rate.nominal_fps());
        let ms = match self.rate {
            TimecodeFrameRate::Fps2997Drop => {
                let dropped_frames = 2 * (total_minutes - (total_minutes / 10));
                let total_frames = total_seconds * 30 + u64::from(self.frames) - dropped_frames;
                (total_frames * 1_001_000 + 15_000) / 30_000
            }
            TimecodeFrameRate::Fps24 | TimecodeFrameRate::Fps25 | TimecodeFrameRate::Fps30 => {
                let frame_ms = (u64::from(self.frames) * 1000 + (nominal / 2)) / nominal;
                total_seconds * 1000 + frame_ms
            }
        };
        Ok(ms)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CueNumber {
    pub major: u32,
    pub minor: u16,
}

impl CueNumber {
    pub fn new(major: u32, minor: u16) -> Self {
        Self { major, minor }
    }
}

impl fmt::Display for CueNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CueTiming {
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    pub delay_ms: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CueLinkMode {
    Manual,
    Follow { offset_ms: u32 },
    Hang { wait_ms: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueNode {
    pub number: CueNumber,
    pub label: String,
    pub trigger_tc: Option<SmpteTimecode>,
    pub timing: CueTiming,
    pub link_mode: CueLinkMode,
    pub targets: Vec<ChannelTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueStack {
    id: String,
    rate: TimecodeFrameRate,
    cues: Vec<CueNode>,
}

impl CueStack {
    pub fn new(id: impl Into<String>, rate: TimecodeFrameRate) -> Result<Self, DmxCueSpecError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(DmxCueSpecError::EmptyStackId);
        }
        Ok(Self {
            id,
            rate,
            cues: Vec::new(),
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn rate(&self) -> TimecodeFrameRate {
        self.rate
    }

    pub fn cues(&self) -> &[CueNode] {
        &self.cues
    }

    pub fn add_cue(&mut self, cue: CueNode) -> Result<(), DmxCueSpecError> {
        if cue.label.trim().is_empty() {
            return Err(DmxCueSpecError::EmptyCueLabel);
        }
        validate_channel_targets(&cue.targets)?;

        if let Some(prev) = self.cues.last() {
            if cue.number <= prev.number {
                return Err(DmxCueSpecError::NonMonotonicCueNumber {
                    previous: prev.number,
                    incoming: cue.number,
                });
            }
        }

        let current_tc_ms = match cue.trigger_tc {
            Some(tc) => {
                if tc.rate != self.rate {
                    return Err(DmxCueSpecError::FrameRateMismatch {
                        required: self.rate,
                        actual: tc.rate,
                    });
                }
                Some(tc.to_total_ms()?)
            }
            None => None,
        };

        if let Some(incoming_ms) = current_tc_ms {
            if let Some(prev_ms) = self.last_trigger_ms()? {
                if incoming_ms <= prev_ms {
                    return Err(DmxCueSpecError::NonMonotonicCueTimecode {
                        previous_ms: prev_ms,
                        incoming_ms,
                    });
                }
            }
            if let Some(prev) = self.cues.last() {
                if let Some(prev_tc) = prev.trigger_tc {
                    let prev_trigger_ms = prev_tc.to_total_ms()?;
                    let auto_ms = match prev.link_mode {
                        CueLinkMode::Manual => None,
                        CueLinkMode::Follow { offset_ms } => {
                            Some(prev_trigger_ms.saturating_add(u64::from(offset_ms)))
                        }
                        CueLinkMode::Hang { wait_ms } => Some(
                            prev_trigger_ms
                                .saturating_add(u64::from(prev.timing.delay_ms))
                                .saturating_add(u64::from(prev.timing.fade_in_ms))
                                .saturating_add(u64::from(wait_ms)),
                        ),
                    };
                    if let Some(planned_auto_ms) = auto_ms {
                        if planned_auto_ms > incoming_ms {
                            return Err(DmxCueSpecError::AutoLinkTimeConflict {
                                planned_auto_ms,
                                trigger_ms: incoming_ms,
                            });
                        }
                    }
                }
            }
        }

        self.cues.push(cue);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), DmxCueSpecError> {
        if self.cues.is_empty() {
            return Err(DmxCueSpecError::EmptyCueStack);
        }
        if let Some(last) = self.cues.last() {
            if last.link_mode != CueLinkMode::Manual {
                return Err(DmxCueSpecError::DanglingAutoLink { cue: last.number });
            }
        }
        Ok(())
    }

    fn last_trigger_ms(&self) -> Result<Option<u64>, DmxCueSpecError> {
        for cue in self.cues.iter().rev() {
            if let Some(tc) = cue.trigger_tc {
                return Ok(Some(tc.to_total_ms()?));
            }
        }
        Ok(None)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CuePlaybackPhase {
    Delaying,
    FadingIn,
    Holding,
    FadingOut,
    Completed,
}

impl CuePlaybackPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Delaying => "延时等待",
            Self::FadingIn => "淡入过渡",
            Self::Holding => "稳定保持",
            Self::FadingOut => "淡出过渡",
            Self::Completed => "已完成",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveCueSummary {
    pub number: CueNumber,
    pub label: String,
    pub phase: CuePlaybackPhase,
    pub intensity_permille: u16,
    pub activation_seq: u64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ChaseDirection {
    Forward,
    Reverse,
    PingPong,
}

impl ChaseDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forward => "正向循环",
            Self::Reverse => "反向循环",
            Self::PingPong => "往返循环",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ChaseTimingMode {
    FixedStepMs {
        step_duration_ms: u32,
    },
    BpmSync {
        bpm_hundredths: u32,
        beats_per_step_numerator: u16,
        beats_per_step_denominator: u16,
    },
}

impl ChaseTimingMode {
    pub fn resolve_step_duration_ms(self) -> Result<u32, DmxCueSpecError> {
        match self {
            Self::FixedStepMs { step_duration_ms } => {
                if step_duration_ms == 0 {
                    return Err(DmxCueSpecError::InvalidChaseTiming {
                        reason: String::from("固定步长必须大于0毫秒"),
                    });
                }
                Ok(step_duration_ms)
            }
            Self::BpmSync {
                bpm_hundredths,
                beats_per_step_numerator,
                beats_per_step_denominator,
            } => {
                if !(MIN_BPM_HUNDREDTHS..=MAX_BPM_HUNDREDTHS).contains(&bpm_hundredths) {
                    return Err(DmxCueSpecError::InvalidChaseTiming {
                        reason: format!(
                            "BPM数值越界：{}（百分之一拍），允许范围为1000至99900",
                            bpm_hundredths
                        ),
                    });
                }
                if beats_per_step_numerator == 0 || beats_per_step_denominator == 0 {
                    return Err(DmxCueSpecError::InvalidChaseTiming {
                        reason: String::from("每步节拍比例的分子与分母均必须大于0"),
                    });
                }
                let numerator = 6_000_000_u64.saturating_mul(u64::from(beats_per_step_numerator));
                let denominator =
                    u64::from(bpm_hundredths).saturating_mul(u64::from(beats_per_step_denominator));
                let rounded = (numerator + (denominator / 2)) / denominator;
                let clamped = rounded.max(1);
                u32::try_from(clamped).map_err(|_| DmxCueSpecError::InvalidChaseTiming {
                    reason: String::from("计算得到的BPM步长超出32位无符号毫秒范围"),
                })
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseStep {
    pub label: String,
    pub targets: Vec<ChannelTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseSpec {
    pub id: String,
    pub direction: ChaseDirection,
    pub timing: ChaseTimingMode,
    pub crossfade_permille: u16,
    pub steps: Vec<ChaseStep>,
}

impl ChaseSpec {
    pub fn validate(&self) -> Result<(), DmxCueSpecError> {
        if self.id.trim().is_empty() {
            return Err(DmxCueSpecError::EmptyChaseId);
        }
        if self.steps.is_empty() {
            return Err(DmxCueSpecError::EmptyChaseSteps {
                id: self.id.clone(),
            });
        }
        if self.crossfade_permille > PERMILLE_MAX {
            return Err(DmxCueSpecError::InvalidCrossfade {
                permille: self.crossfade_permille,
            });
        }
        let _ = self.timing.resolve_step_duration_ms()?;
        for step in &self.steps {
            if step.label.trim().is_empty() {
                return Err(DmxCueSpecError::EmptyChaseStepLabel {
                    id: self.id.clone(),
                });
            }
            validate_channel_targets(&step.targets)?;
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ChaseRunStatus {
    Stopped,
    Running,
    Paused,
}

impl ChaseRunStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Running => "运行中",
            Self::Paused => "已暂停",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseDiagnostic {
    pub id: String,
    pub status: ChaseRunStatus,
    pub direction: ChaseDirection,
    pub current_step: usize,
    pub previous_step: Option<usize>,
    pub step_progress_permille: u16,
    pub total_steps_executed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineSnapshot {
    pub current_time_ms: u64,
    pub master_dimmer_permille: u16,
    pub active_cues: Vec<ActiveCueSummary>,
    pub chase_states: BTreeMap<String, ChaseDiagnostic>,
    pub merged_frame: BTreeMap<DmxAddress, u8>,
    pub conflict_channels: BTreeSet<DmxAddress>,
    pub rejected_timecode_count: u64,
    pub fnv1a_64_fingerprint: u64,
    pub canonical_payload: String,
    pub diagnostic_summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DmxCueSpecError {
    EmptyStackId,
    InvalidUniverse {
        universe: u16,
    },
    InvalidChannel {
        channel: u16,
    },
    DuplicateChannel {
        address: DmxAddress,
    },
    InvalidTimecode {
        reason: String,
    },
    FrameRateMismatch {
        required: TimecodeFrameRate,
        actual: TimecodeFrameRate,
    },
    TimecodeRegression {
        previous_ms: u64,
        incoming_ms: u64,
    },
    EmptyCueLabel,
    NonMonotonicCueNumber {
        previous: CueNumber,
        incoming: CueNumber,
    },
    NonMonotonicCueTimecode {
        previous_ms: u64,
        incoming_ms: u64,
    },
    AutoLinkTimeConflict {
        planned_auto_ms: u64,
        trigger_ms: u64,
    },
    EmptyCueStack,
    DanglingAutoLink {
        cue: CueNumber,
    },
    CueNotFound {
        cue: CueNumber,
    },
    InvalidMasterDimmer {
        permille: u16,
    },
    EmptyChaseId,
    EmptyChaseStepLabel {
        id: String,
    },
    DuplicateChaseId {
        id: String,
    },
    ChaseNotFound {
        id: String,
    },
    EmptyChaseSteps {
        id: String,
    },
    InvalidChaseTiming {
        reason: String,
    },
    InvalidCrossfade {
        permille: u16,
    },
}

impl fmt::Display for DmxCueSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyStackId => write!(f, "Cue堆栈标识不能为空"),
            Self::InvalidUniverse { universe } => {
                write!(
                    f,
                    "DMX域编号越界：{}，允许范围为0至{}",
                    universe, DMX_MAX_UNIVERSE
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "DMX通道编号越界：{}，允许范围为{}至{}",
                    channel, DMX_MIN_CHANNEL, DMX_MAX_CHANNEL
                )
            }
            Self::DuplicateChannel { address } => {
                write!(
                    f,
                    "存在重复的DMX通道定义：域{}通道{}",
                    address.universe, address.channel
                )
            }
            Self::InvalidTimecode { reason } => write!(f, "时间码无效：{}", reason),
            Self::FrameRateMismatch { required, actual } => {
                write!(
                    f,
                    "时间码帧率不匹配：要求{}，实际收到{}",
                    required.label_zh(),
                    actual.label_zh()
                )
            }
            Self::TimecodeRegression {
                previous_ms,
                incoming_ms,
            } => {
                write!(
                    f,
                    "时间码发生倒退：当前已推进至{}毫秒，拒绝{}毫秒",
                    previous_ms, incoming_ms
                )
            }
            Self::EmptyCueLabel => write!(f, "Cue名称标签不能为空"),
            Self::NonMonotonicCueNumber { previous, incoming } => {
                write!(
                    f,
                    "Cue编号未严格递增：前序编号{}，新编号{}",
                    previous, incoming
                )
            }
            Self::NonMonotonicCueTimecode {
                previous_ms,
                incoming_ms,
            } => {
                write!(
                    f,
                    "Cue时间码触发点未严格递增：前序{}毫秒，新触发点{}毫秒",
                    previous_ms, incoming_ms
                )
            }
            Self::AutoLinkTimeConflict {
                planned_auto_ms,
                trigger_ms,
            } => {
                write!(
                    f,
                    "自动跳转时间与显式时间码冲突：自动跳转计划在{}毫秒，晚于显式触发点{}毫秒",
                    planned_auto_ms, trigger_ms
                )
            }
            Self::EmptyCueStack => write!(f, "Cue堆栈不能为空"),
            Self::DanglingAutoLink { cue } => {
                write!(f, "末尾Cue编号{}不能配置自动跳转模式", cue)
            }
            Self::CueNotFound { cue } => write!(f, "未找到指定的Cue编号：{}", cue),
            Self::InvalidMasterDimmer { permille } => {
                write!(
                    f,
                    "主控调光比例越界：{}，允许范围为0至{}",
                    permille, PERMILLE_MAX
                )
            }
            Self::EmptyChaseId => write!(f, "追光序列标识不能为空"),
            Self::EmptyChaseStepLabel { id } => {
                write!(f, "追光序列{}包含空名称步进节点", id)
            }
            Self::DuplicateChaseId { id } => write!(f, "追光序列标识重复：{}", id),
            Self::ChaseNotFound { id } => write!(f, "未找到指定的追光序列：{}", id),
            Self::EmptyChaseSteps { id } => write!(f, "追光序列{}至少需要包含一个步进节点", id),
            Self::InvalidChaseTiming { reason } => write!(f, "追光步长配置无效：{}", reason),
            Self::InvalidCrossfade { permille } => {
                write!(
                    f,
                    "追光交叉淡化比例越界：{}，允许范围为0至{}",
                    permille, PERMILLE_MAX
                )
            }
        }
    }
}

impl std::error::Error for DmxCueSpecError {}

#[derive(Clone, Debug)]
struct ActiveCueInstance {
    cue_index: usize,
    activation_seq: u64,
    triggered_at_ms: u64,
    release_at_ms: Option<u64>,
    release_start_intensity_permille: u16,
    phase: CuePlaybackPhase,
    intensity_permille: u16,
    ltp_baselines: BTreeMap<DmxAddress, u8>,
    auto_link_dispatched: bool,
}

#[derive(Clone, Debug)]
struct ChaseRunner {
    spec: ChaseSpec,
    step_duration_ms: u32,
    status: ChaseRunStatus,
    current_step: usize,
    previous_step: Option<usize>,
    ping_pong_forward: bool,
    step_elapsed_ms: u64,
    last_tick_ms: u64,
    activation_seq: u64,
    total_steps_executed: u64,
}

impl ChaseRunner {
    fn new(spec: ChaseSpec) -> Result<Self, DmxCueSpecError> {
        spec.validate()?;
        let step_duration_ms = spec.timing.resolve_step_duration_ms()?;
        let initial_step = match spec.direction {
            ChaseDirection::Reverse => spec.steps.len().saturating_sub(1),
            ChaseDirection::Forward | ChaseDirection::PingPong => 0,
        };
        Ok(Self {
            spec,
            step_duration_ms,
            status: ChaseRunStatus::Stopped,
            current_step: initial_step,
            previous_step: None,
            ping_pong_forward: true,
            step_elapsed_ms: 0,
            last_tick_ms: 0,
            activation_seq: 0,
            total_steps_executed: 0,
        })
    }

    fn start(&mut self, now_ms: u64, seq: u64) {
        self.status = ChaseRunStatus::Running;
        self.current_step = match self.spec.direction {
            ChaseDirection::Reverse => self.spec.steps.len().saturating_sub(1),
            ChaseDirection::Forward | ChaseDirection::PingPong => 0,
        };
        self.previous_step = None;
        self.ping_pong_forward = true;
        self.step_elapsed_ms = 0;
        self.last_tick_ms = now_ms;
        self.activation_seq = seq;
        self.total_steps_executed = 1;
    }

    fn pause(&mut self, now_ms: u64) {
        if self.status == ChaseRunStatus::Running {
            self.advance_to(now_ms);
            self.status = ChaseRunStatus::Paused;
        }
    }

    fn resume(&mut self, now_ms: u64) {
        if self.status == ChaseRunStatus::Paused {
            self.status = ChaseRunStatus::Running;
            self.last_tick_ms = now_ms;
        }
    }

    fn set_direction(&mut self, direction: ChaseDirection) {
        self.spec.direction = direction;
        if direction == ChaseDirection::PingPong {
            self.ping_pong_forward = true;
        }
    }

    fn manual_step(&mut self, now_ms: u64, forward: bool, seq: u64) {
        let next = self.compute_manual_next(forward);
        self.previous_step = Some(self.current_step);
        self.current_step = next;
        self.step_elapsed_ms = 0;
        self.last_tick_ms = now_ms;
        self.activation_seq = seq;
        self.total_steps_executed = self.total_steps_executed.saturating_add(1);
        if self.status == ChaseRunStatus::Stopped {
            self.status = ChaseRunStatus::Paused;
        }
    }

    fn advance_to(&mut self, now_ms: u64) {
        if self.status != ChaseRunStatus::Running {
            return;
        }
        if now_ms <= self.last_tick_ms {
            return;
        }
        let delta = now_ms - self.last_tick_ms;
        self.last_tick_ms = now_ms;
        let duration = u64::from(self.step_duration_ms);
        self.step_elapsed_ms = self.step_elapsed_ms.saturating_add(delta);
        while self.step_elapsed_ms >= duration {
            self.step_elapsed_ms -= duration;
            let next = self.compute_auto_next();
            self.previous_step = Some(self.current_step);
            self.current_step = next;
            self.total_steps_executed = self.total_steps_executed.saturating_add(1);
        }
    }

    fn compute_manual_next(&self, forward: bool) -> usize {
        let count = self.spec.steps.len();
        if count <= 1 {
            return 0;
        }
        if forward {
            (self.current_step + 1) % count
        } else if self.current_step == 0 {
            count - 1
        } else {
            self.current_step - 1
        }
    }

    fn compute_auto_next(&mut self) -> usize {
        let count = self.spec.steps.len();
        if count <= 1 {
            return 0;
        }
        match self.spec.direction {
            ChaseDirection::Forward => (self.current_step + 1) % count,
            ChaseDirection::Reverse => {
                if self.current_step == 0 {
                    count - 1
                } else {
                    self.current_step - 1
                }
            }
            ChaseDirection::PingPong => {
                if self.ping_pong_forward {
                    if self.current_step + 1 >= count {
                        self.ping_pong_forward = false;
                        self.current_step.saturating_sub(1)
                    } else {
                        self.current_step + 1
                    }
                } else if self.current_step == 0 {
                    self.ping_pong_forward = true;
                    1
                } else {
                    self.current_step - 1
                }
            }
        }
    }

    fn current_blend_permille(&self) -> u16 {
        if self.previous_step.is_none() || self.spec.crossfade_permille == 0 {
            return PERMILLE_MAX;
        }
        let fade_window_ms =
            (u64::from(self.step_duration_ms) * u64::from(self.spec.crossfade_permille) + 500)
                / u64::from(PERMILLE_MAX);
        if fade_window_ms == 0 || self.step_elapsed_ms >= fade_window_ms {
            return PERMILLE_MAX;
        }
        let scaled = (self.step_elapsed_ms * u64::from(PERMILLE_MAX) + (fade_window_ms / 2))
            / fade_window_ms;
        clamp_u64_to_permille(scaled)
    }

    fn step_progress_permille(&self) -> u16 {
        let duration = u64::from(self.step_duration_ms);
        if duration == 0 {
            return PERMILLE_MAX;
        }
        let scaled = (self.step_elapsed_ms * u64::from(PERMILLE_MAX) + (duration / 2)) / duration;
        clamp_u64_to_permille(scaled)
    }

    fn diagnostic(&self) -> ChaseDiagnostic {
        ChaseDiagnostic {
            id: self.spec.id.clone(),
            status: self.status,
            direction: self.spec.direction,
            current_step: self.current_step,
            previous_step: self.previous_step,
            step_progress_permille: self.step_progress_permille(),
            total_steps_executed: self.total_steps_executed,
        }
    }
}

pub struct DmxTimecodeEngine {
    stack: CueStack,
    chases: BTreeMap<String, ChaseRunner>,
    master_dimmer_permille: u16,
    current_time_ms: u64,
    has_received_timecode: bool,
    next_activation_seq: u64,
    triggered_cue_indices: BTreeSet<usize>,
    active_cues: Vec<ActiveCueInstance>,
    merged_frame: BTreeMap<DmxAddress, u8>,
    conflict_channels: BTreeSet<DmxAddress>,
    rejected_timecode_count: u64,
}

impl DmxTimecodeEngine {
    pub fn new(stack: CueStack) -> Result<Self, DmxCueSpecError> {
        stack.validate()?;
        Ok(Self {
            stack,
            chases: BTreeMap::new(),
            master_dimmer_permille: PERMILLE_MAX,
            current_time_ms: 0,
            has_received_timecode: false,
            next_activation_seq: 1,
            triggered_cue_indices: BTreeSet::new(),
            active_cues: Vec::new(),
            merged_frame: BTreeMap::new(),
            conflict_channels: BTreeSet::new(),
            rejected_timecode_count: 0,
        })
    }

    pub fn set_master_dimmer(&mut self, permille: u16) -> Result<(), DmxCueSpecError> {
        if permille > PERMILLE_MAX {
            return Err(DmxCueSpecError::InvalidMasterDimmer { permille });
        }
        self.master_dimmer_permille = permille;
        self.recompute_merged_frame();
        Ok(())
    }

    pub fn register_chase(&mut self, spec: ChaseSpec) -> Result<(), DmxCueSpecError> {
        spec.validate()?;
        if self.chases.contains_key(&spec.id) {
            return Err(DmxCueSpecError::DuplicateChaseId { id: spec.id });
        }
        let id = spec.id.clone();
        let runner = ChaseRunner::new(spec)?;
        self.chases.insert(id, runner);
        Ok(())
    }

    pub fn start_chase(&mut self, chase_id: &str) -> Result<(), DmxCueSpecError> {
        let seq = self.allocate_seq();
        let now = self.current_time_ms;
        let Some(runner) = self.chases.get_mut(chase_id) else {
            return Err(DmxCueSpecError::ChaseNotFound {
                id: chase_id.to_string(),
            });
        };
        runner.start(now, seq);
        self.recompute_merged_frame();
        Ok(())
    }

    pub fn pause_chase(&mut self, chase_id: &str) -> Result<(), DmxCueSpecError> {
        let now = self.current_time_ms;
        let Some(runner) = self.chases.get_mut(chase_id) else {
            return Err(DmxCueSpecError::ChaseNotFound {
                id: chase_id.to_string(),
            });
        };
        runner.pause(now);
        self.recompute_merged_frame();
        Ok(())
    }

    pub fn resume_chase(&mut self, chase_id: &str) -> Result<(), DmxCueSpecError> {
        let now = self.current_time_ms;
        let Some(runner) = self.chases.get_mut(chase_id) else {
            return Err(DmxCueSpecError::ChaseNotFound {
                id: chase_id.to_string(),
            });
        };
        runner.resume(now);
        self.recompute_merged_frame();
        Ok(())
    }

    pub fn set_chase_direction(
        &mut self,
        chase_id: &str,
        direction: ChaseDirection,
    ) -> Result<(), DmxCueSpecError> {
        let Some(runner) = self.chases.get_mut(chase_id) else {
            return Err(DmxCueSpecError::ChaseNotFound {
                id: chase_id.to_string(),
            });
        };
        runner.set_direction(direction);
        Ok(())
    }

    pub fn manual_step_chase(
        &mut self,
        chase_id: &str,
        forward: bool,
    ) -> Result<(), DmxCueSpecError> {
        let seq = self.allocate_seq();
        let now = self.current_time_ms;
        let Some(runner) = self.chases.get_mut(chase_id) else {
            return Err(DmxCueSpecError::ChaseNotFound {
                id: chase_id.to_string(),
            });
        };
        runner.manual_step(now, forward, seq);
        self.recompute_merged_frame();
        Ok(())
    }

    pub fn trigger_manual_cue(&mut self, cue_number: CueNumber) -> Result<(), DmxCueSpecError> {
        let Some(cue_index) = self
            .stack
            .cues()
            .iter()
            .position(|c| c.number == cue_number)
        else {
            return Err(DmxCueSpecError::CueNotFound { cue: cue_number });
        };
        let now = self.current_time_ms;
        self.activate_cue(cue_index, now);
        self.update_active_cues(now);
        self.recompute_merged_frame();
        Ok(())
    }

    pub fn ingest_timecode(
        &mut self,
        tc: SmpteTimecode,
    ) -> Result<EngineSnapshot, DmxCueSpecError> {
        if tc.rate != self.stack.rate() {
            self.rejected_timecode_count = self.rejected_timecode_count.saturating_add(1);
            return Err(DmxCueSpecError::FrameRateMismatch {
                required: self.stack.rate(),
                actual: tc.rate,
            });
        }
        let incoming_ms = match tc.to_total_ms() {
            Ok(ms) => ms,
            Err(err) => {
                self.rejected_timecode_count = self.rejected_timecode_count.saturating_add(1);
                return Err(err);
            }
        };
        if self.has_received_timecode && incoming_ms < self.current_time_ms {
            self.rejected_timecode_count = self.rejected_timecode_count.saturating_add(1);
            return Err(DmxCueSpecError::TimecodeRegression {
                previous_ms: self.current_time_ms,
                incoming_ms,
            });
        }

        self.has_received_timecode = true;
        self.current_time_ms = incoming_ms;

        self.process_timecode_triggers(incoming_ms)?;
        self.process_auto_links(incoming_ms);
        self.update_active_cues(incoming_ms);
        for runner in self.chases.values_mut() {
            runner.advance_to(incoming_ms);
        }
        self.recompute_merged_frame();
        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let mut active_cues = Vec::with_capacity(self.active_cues.len());
        for inst in &self.active_cues {
            if let Some(cue) = self.stack.cues().get(inst.cue_index) {
                active_cues.push(ActiveCueSummary {
                    number: cue.number,
                    label: cue.label.clone(),
                    phase: inst.phase,
                    intensity_permille: inst.intensity_permille,
                    activation_seq: inst.activation_seq,
                });
            }
        }

        let mut chase_states = BTreeMap::new();
        for (id, runner) in &self.chases {
            chase_states.insert(id.clone(), runner.diagnostic());
        }

        let canonical_payload = build_canonical_payload(
            self.stack.id(),
            self.current_time_ms,
            self.master_dimmer_permille,
            &active_cues,
            &chase_states,
            &self.merged_frame,
            &self.conflict_channels,
            self.rejected_timecode_count,
        );
        let fnv1a_64_fingerprint = compute_fnv1a_64(canonical_payload.as_bytes());
        let diagnostic_summary_zh = build_diagnostic_summary_zh(
            self.stack.id(),
            self.current_time_ms,
            self.master_dimmer_permille,
            &active_cues,
            &chase_states,
            &self.conflict_channels,
            self.rejected_timecode_count,
            fnv1a_64_fingerprint,
        );

        EngineSnapshot {
            current_time_ms: self.current_time_ms,
            master_dimmer_permille: self.master_dimmer_permille,
            active_cues,
            chase_states,
            merged_frame: self.merged_frame.clone(),
            conflict_channels: self.conflict_channels.clone(),
            rejected_timecode_count: self.rejected_timecode_count,
            fnv1a_64_fingerprint,
            canonical_payload,
            diagnostic_summary_zh,
        }
    }

    fn allocate_seq(&mut self) -> u64 {
        let seq = self.next_activation_seq;
        self.next_activation_seq = self.next_activation_seq.saturating_add(1);
        seq
    }

    fn process_timecode_triggers(&mut self, now_ms: u64) -> Result<(), DmxCueSpecError> {
        let mut to_trigger = Vec::new();
        for (idx, cue) in self.stack.cues().iter().enumerate() {
            if self.triggered_cue_indices.contains(&idx) {
                continue;
            }
            if let Some(tc) = cue.trigger_tc {
                let trigger_ms = tc.to_total_ms()?;
                if trigger_ms <= now_ms {
                    to_trigger.push((idx, trigger_ms));
                }
            }
        }
        for (idx, trigger_ms) in to_trigger {
            self.activate_cue(idx, trigger_ms);
        }
        Ok(())
    }

    fn process_auto_links(&mut self, now_ms: u64) {
        loop {
            let mut pending: Option<(usize, usize, u64)> = None;
            for (pos, inst) in self.active_cues.iter().enumerate() {
                if inst.auto_link_dispatched {
                    continue;
                }
                let Some(cue) = self.stack.cues().get(inst.cue_index) else {
                    continue;
                };
                let next_index = inst.cue_index + 1;
                if next_index >= self.stack.cues().len() {
                    continue;
                }
                let fire_at = match cue.link_mode {
                    CueLinkMode::Manual => None,
                    CueLinkMode::Follow { offset_ms } => {
                        Some(inst.triggered_at_ms.saturating_add(u64::from(offset_ms)))
                    }
                    CueLinkMode::Hang { wait_ms } => Some(
                        inst.triggered_at_ms
                            .saturating_add(u64::from(cue.timing.delay_ms))
                            .saturating_add(u64::from(cue.timing.fade_in_ms))
                            .saturating_add(u64::from(wait_ms)),
                    ),
                };
                if let Some(fire_ms) = fire_at {
                    if fire_ms <= now_ms && !self.triggered_cue_indices.contains(&next_index) {
                        pending = Some((pos, next_index, fire_ms));
                        break;
                    }
                }
            }
            if let Some((pos, next_index, fire_ms)) = pending {
                if let Some(inst) = self.active_cues.get_mut(pos) {
                    inst.auto_link_dispatched = true;
                }
                self.activate_cue(next_index, fire_ms);
            } else {
                break;
            }
        }
    }

    fn activate_cue(&mut self, cue_index: usize, trigger_ms: u64) {
        self.update_active_cues(trigger_ms);
        self.recompute_merged_frame();

        for inst in &mut self.active_cues {
            if inst.release_at_ms.is_none() {
                let current_intensity = match self.stack.cues().get(inst.cue_index) {
                    Some(c) => {
                        compute_fade_in_intensity(inst.triggered_at_ms, trigger_ms, c.timing)
                    }
                    None => inst.intensity_permille,
                };
                inst.release_at_ms = Some(trigger_ms);
                inst.release_start_intensity_permille = current_intensity;
            }
        }

        let mut ltp_baselines = BTreeMap::new();
        if let Some(cue) = self.stack.cues().get(cue_index) {
            for target in &cue.targets {
                if target.policy == ChannelMergePolicy::Ltp {
                    let prev_val = match self.merged_frame.get(&target.address) {
                        Some(v) => *v,
                        None => 0,
                    };
                    ltp_baselines.insert(target.address, prev_val);
                }
            }
        }

        let seq = self.allocate_seq();
        self.triggered_cue_indices.insert(cue_index);
        self.active_cues.push(ActiveCueInstance {
            cue_index,
            activation_seq: seq,
            triggered_at_ms: trigger_ms,
            release_at_ms: None,
            release_start_intensity_permille: PERMILLE_MAX,
            phase: CuePlaybackPhase::Delaying,
            intensity_permille: 0,
            ltp_baselines,
            auto_link_dispatched: false,
        });
    }

    fn update_active_cues(&mut self, now_ms: u64) {
        for inst in &mut self.active_cues {
            let Some(cue) = self.stack.cues().get(inst.cue_index) else {
                inst.phase = CuePlaybackPhase::Completed;
                inst.intensity_permille = 0;
                continue;
            };
            if let Some(rel_ms) = inst.release_at_ms {
                if now_ms < rel_ms {
                    let (phase, intensity) =
                        evaluate_cue_in_phase(inst.triggered_at_ms, now_ms, cue.timing);
                    inst.phase = phase;
                    inst.intensity_permille = intensity;
                } else if cue.timing.fade_out_ms == 0 {
                    inst.phase = CuePlaybackPhase::Completed;
                    inst.intensity_permille = 0;
                } else {
                    let elapsed = now_ms - rel_ms;
                    let fade_out = u64::from(cue.timing.fade_out_ms);
                    if elapsed >= fade_out {
                        inst.phase = CuePlaybackPhase::Completed;
                        inst.intensity_permille = 0;
                    } else {
                        let remaining = fade_out - elapsed;
                        let start_i = u64::from(inst.release_start_intensity_permille);
                        let scaled = (start_i * remaining + (fade_out / 2)) / fade_out;
                        inst.phase = CuePlaybackPhase::FadingOut;
                        inst.intensity_permille = clamp_u64_to_permille(scaled);
                    }
                }
            } else {
                let (phase, intensity) =
                    evaluate_cue_in_phase(inst.triggered_at_ms, now_ms, cue.timing);
                inst.phase = phase;
                inst.intensity_permille = intensity;
            }
        }
        self.active_cues
            .retain(|inst| inst.phase != CuePlaybackPhase::Completed);
    }

    fn recompute_merged_frame(&mut self) {
        let mut htp_values: BTreeMap<DmxAddress, u8> = BTreeMap::new();
        let mut ltp_values: BTreeMap<DmxAddress, (u64, u8)> = BTreeMap::new();
        let mut seen_htp: BTreeSet<DmxAddress> = BTreeSet::new();
        let mut seen_ltp: BTreeSet<DmxAddress> = BTreeSet::new();

        for inst in &self.active_cues {
            let Some(cue) = self.stack.cues().get(inst.cue_index) else {
                continue;
            };
            for target in &cue.targets {
                match target.policy {
                    ChannelMergePolicy::Htp => {
                        seen_htp.insert(target.address);
                        let val = scale_u8_permille(target.value, inst.intensity_permille);
                        let entry = htp_values.entry(target.address).or_insert(0);
                        if val > *entry {
                            *entry = val;
                        }
                    }
                    ChannelMergePolicy::Ltp => {
                        seen_ltp.insert(target.address);
                        let baseline = match inst.ltp_baselines.get(&target.address) {
                            Some(v) => *v,
                            None => 0,
                        };
                        let val = lerp_u8_permille(baseline, target.value, inst.intensity_permille);
                        match ltp_values.get_mut(&target.address) {
                            Some((seq, cur)) => {
                                if inst.activation_seq >= *seq {
                                    *seq = inst.activation_seq;
                                    *cur = val;
                                }
                            }
                            None => {
                                ltp_values.insert(target.address, (inst.activation_seq, val));
                            }
                        }
                    }
                }
            }
        }

        for runner in self.chases.values() {
            if runner.status == ChaseRunStatus::Stopped {
                continue;
            }
            let Some(curr_step) = runner.spec.steps.get(runner.current_step) else {
                continue;
            };
            let blend = runner.current_blend_permille();
            let prev_inv = PERMILLE_MAX.saturating_sub(blend);

            let mut prev_map: BTreeMap<DmxAddress, ChannelTarget> = BTreeMap::new();
            if let Some(prev_idx) = runner.previous_step {
                if let Some(prev_step) = runner.spec.steps.get(prev_idx) {
                    for t in &prev_step.targets {
                        prev_map.insert(t.address, *t);
                    }
                }
            }

            let mut curr_map: BTreeMap<DmxAddress, ChannelTarget> = BTreeMap::new();
            for t in &curr_step.targets {
                curr_map.insert(t.address, *t);
            }

            let mut all_addrs: BTreeSet<DmxAddress> = BTreeSet::new();
            all_addrs.extend(prev_map.keys().copied());
            all_addrs.extend(curr_map.keys().copied());

            for addr in all_addrs {
                let prev_t = prev_map.get(&addr).copied();
                let curr_t = curr_map.get(&addr).copied();
                let policy = match (curr_t, prev_t) {
                    (Some(t), _) => t.policy,
                    (None, Some(t)) => t.policy,
                    (None, None) => ChannelMergePolicy::Htp,
                };
                let prev_val = match prev_t {
                    Some(t) => t.value,
                    None => 0,
                };
                let curr_val = match curr_t {
                    Some(t) => t.value,
                    None => 0,
                };

                match policy {
                    ChannelMergePolicy::Htp => {
                        seen_htp.insert(addr);
                        let p_scaled = scale_u8_permille(prev_val, prev_inv);
                        let c_scaled = scale_u8_permille(curr_val, blend);
                        let combined = p_scaled.max(c_scaled);
                        let entry = htp_values.entry(addr).or_insert(0);
                        if combined > *entry {
                            *entry = combined;
                        }
                    }
                    ChannelMergePolicy::Ltp => {
                        seen_ltp.insert(addr);
                        let val = lerp_u8_permille(prev_val, curr_val, blend);
                        match ltp_values.get_mut(&addr) {
                            Some((seq, cur)) => {
                                if runner.activation_seq >= *seq {
                                    *seq = runner.activation_seq;
                                    *cur = val;
                                }
                            }
                            None => {
                                ltp_values.insert(addr, (runner.activation_seq, val));
                            }
                        }
                    }
                }
            }
        }

        let mut conflicts = BTreeSet::new();
        for addr in &seen_htp {
            if seen_ltp.contains(addr) {
                conflicts.insert(*addr);
            }
        }

        let mut merged = BTreeMap::new();
        for (addr, raw_htp) in htp_values {
            let scaled = scale_u8_permille(raw_htp, self.master_dimmer_permille);
            merged.insert(addr, scaled);
        }
        for (addr, (_seq, ltp_val)) in ltp_values {
            merged.insert(addr, ltp_val);
        }

        self.conflict_channels = conflicts;
        self.merged_frame = merged;
    }
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn verify_snapshot_fingerprint(snapshot: &EngineSnapshot) -> bool {
    compute_fnv1a_64(snapshot.canonical_payload.as_bytes()) == snapshot.fnv1a_64_fingerprint
}

fn validate_channel_targets(targets: &[ChannelTarget]) -> Result<(), DmxCueSpecError> {
    let mut seen = BTreeSet::new();
    for target in targets {
        let _ = DmxAddress::new(target.address.universe, target.address.channel)?;
        if !seen.insert(target.address) {
            return Err(DmxCueSpecError::DuplicateChannel {
                address: target.address,
            });
        }
    }
    Ok(())
}

fn clamp_u64_to_permille(value: u64) -> u16 {
    let clamped = value.min(u64::from(PERMILLE_MAX));
    match u16::try_from(clamped) {
        Ok(v) => v,
        Err(_) => PERMILLE_MAX,
    }
}

fn evaluate_cue_in_phase(
    triggered_at_ms: u64,
    now_ms: u64,
    timing: CueTiming,
) -> (CuePlaybackPhase, u16) {
    let elapsed = now_ms.saturating_sub(triggered_at_ms);
    let delay = u64::from(timing.delay_ms);
    if elapsed < delay {
        return (CuePlaybackPhase::Delaying, 0);
    }
    let after_delay = elapsed - delay;
    let fade_in = u64::from(timing.fade_in_ms);
    if fade_in == 0 || after_delay >= fade_in {
        return (CuePlaybackPhase::Holding, PERMILLE_MAX);
    }
    let scaled = (after_delay * u64::from(PERMILLE_MAX) + (fade_in / 2)) / fade_in;
    (CuePlaybackPhase::FadingIn, clamp_u64_to_permille(scaled))
}

fn compute_fade_in_intensity(triggered_at_ms: u64, now_ms: u64, timing: CueTiming) -> u16 {
    let (_phase, intensity) = evaluate_cue_in_phase(triggered_at_ms, now_ms, timing);
    intensity
}

fn scale_u8_permille(value: u8, permille: u16) -> u8 {
    let scaled = (u32::from(value) * u32::from(permille) + 500) / u32::from(PERMILLE_MAX);
    match u8::try_from(scaled.min(255)) {
        Ok(v) => v,
        Err(_) => 255,
    }
}

fn lerp_u8_permille(start: u8, end: u8, permille: u16) -> u8 {
    let s = i32::from(start);
    let e = i32::from(end);
    let diff = e - s;
    let numer = diff * i32::from(permille);
    let rounded = if numer >= 0 {
        (numer + 500) / i32::from(PERMILLE_MAX)
    } else {
        (numer - 500) / i32::from(PERMILLE_MAX)
    };
    let result = (s + rounded).clamp(0, 255);
    match u8::try_from(result) {
        Ok(v) => v,
        Err(_) => 0,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_canonical_payload(
    stack_id: &str,
    current_time_ms: u64,
    master_dimmer_permille: u16,
    active_cues: &[ActiveCueSummary],
    chase_states: &BTreeMap<String, ChaseDiagnostic>,
    merged_frame: &BTreeMap<DmxAddress, u8>,
    conflict_channels: &BTreeSet<DmxAddress>,
    rejected_timecode_count: u64,
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "stack={};t={};master={};rejected={};",
        stack_id, current_time_ms, master_dimmer_permille, rejected_timecode_count
    ));
    out.push_str("cues=[");
    for (i, cue) in active_cues.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{}:{}:{}:{}",
            cue.number,
            cue.phase.label_zh(),
            cue.intensity_permille,
            cue.activation_seq
        ));
    }
    out.push_str("];chases=[");
    for (i, (id, st)) in chase_states.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{}:{}:{}:{}:{}:{}",
            id,
            st.status.label_zh(),
            st.direction.label_zh(),
            st.current_step,
            st.step_progress_permille,
            st.total_steps_executed
        ));
    }
    out.push_str("];frame=[");
    for (i, (addr, val)) in merged_frame.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("u{}c{}={}", addr.universe, addr.channel, val));
    }
    out.push_str("];conflicts=[");
    for (i, addr) in conflict_channels.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("u{}c{}", addr.universe, addr.channel));
    }
    out.push(']');
    out
}

#[allow(clippy::too_many_arguments)]
fn build_diagnostic_summary_zh(
    stack_id: &str,
    current_time_ms: u64,
    master_dimmer_permille: u16,
    active_cues: &[ActiveCueSummary],
    chase_states: &BTreeMap<String, ChaseDiagnostic>,
    conflict_channels: &BTreeSet<DmxAddress>,
    rejected_timecode_count: u64,
    fingerprint: u64,
) -> String {
    let cue_desc = if active_cues.is_empty() {
        String::from("无活跃Cue")
    } else {
        active_cues
            .iter()
            .map(|c| {
                format!(
                    "Cue {}（{}，强度{}‰）",
                    c.number,
                    c.phase.label_zh(),
                    c.intensity_permille
                )
            })
            .collect::<Vec<String>>()
            .join("、")
    };

    let chase_desc = if chase_states.is_empty() {
        String::from("无追光序列")
    } else {
        chase_states
            .values()
            .map(|st| {
                format!(
                    "{}[{}|{}|当前第{}步|累计{}步]",
                    st.id,
                    st.status.label_zh(),
                    st.direction.label_zh(),
                    st.current_step + 1,
                    st.total_steps_executed
                )
            })
            .collect::<Vec<String>>()
            .join("、")
    };

    let conflict_desc = if conflict_channels.is_empty() {
        String::from("无冲突通道")
    } else {
        conflict_channels
            .iter()
            .map(|a| format!("域{}通道{}", a.universe, a.channel))
            .collect::<Vec<String>>()
            .join("、")
    };

    format!(
        "堆栈{} | 时间{}毫秒 | 主控调光{}‰ | 活跃Cue（{}个）：{} | 追光：{} | 冲突通道：{} | 越界或倒退时间码拒绝{}次 | 指纹{:016x}",
        stack_id,
        current_time_ms,
        master_dimmer_permille,
        active_cues.len(),
        cue_desc,
        chase_desc,
        conflict_desc,
        rejected_timecode_count,
        fingerprint
    )
}

#[cfg(test)]
mod tests;
