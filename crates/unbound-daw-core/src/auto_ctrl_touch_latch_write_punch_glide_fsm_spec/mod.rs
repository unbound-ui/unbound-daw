use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_VALUE: f64 = 0.0;
const DEFAULT_MAX_VALUE: f64 = 1.0;
const DEFAULT_GLIDE_MS: u32 = 250;
const MAX_GLIDE_MS: u32 = 30_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_AUDIT_EVENTS: usize = 4_096;
const MAX_LANES: usize = 256;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}

impl AutomationMode {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::Read => "读取(Read)",
            Self::Touch => "触摸(Touch)",
            Self::Latch => "锁存(Latch)",
            Self::Write => "覆写(Write)",
            Self::Trim => "微调(Trim)",
        }
    }

    pub fn is_write_capable(self) -> bool {
        !matches!(self, Self::Read)
    }

    pub fn requires_touch_to_punch_in(self) -> bool {
        matches!(self, Self::Touch | Self::Latch | Self::Trim)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsmPhase {
    IdleRead,
    WriteArmed,
    TouchWriting,
    LatchWriting,
    WriteWriting,
    TrimWriting,
    Gliding,
    LockedReadOnly,
}

impl FsmPhase {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::IdleRead => "空闲读取",
            Self::WriteArmed => "覆写待命",
            Self::TouchWriting => "触摸写入中",
            Self::LatchWriting => "锁存写入中",
            Self::WriteWriting => "覆写写入中",
            Self::TrimWriting => "微调写入中",
            Self::Gliding => "释放平滑回弹中",
            Self::LockedReadOnly => "只读锁定",
        }
    }

    pub fn is_recording(self) -> bool {
        matches!(
            self,
            Self::TouchWriting
                | Self::LatchWriting
                | Self::WriteWriting
                | Self::TrimWriting
                | Self::Gliding
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlideCurve {
    Linear,
    EaseOutQuad,
    EaseInOutCubic,
    SCurveSmoothstep,
    ExponentialDecay,
}

impl GlideCurve {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::Linear => "线性回弹",
            Self::EaseOutQuad => "二次缓出",
            Self::EaseInOutCubic => "三次缓入缓出",
            Self::SCurveSmoothstep => "平滑S型曲线",
            Self::ExponentialDecay => "指数衰减回弹",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteSafeguardPolicy {
    None,
    AutoDowngradeToTouch,
    AutoDowngradeToLatch,
    AutoDowngradeToRead,
}

impl WriteSafeguardPolicy {
    pub fn target_mode(self) -> Option<AutomationMode> {
        match self {
            Self::None => None,
            Self::AutoDowngradeToTouch => Some(AutomationMode::Touch),
            Self::AutoDowngradeToLatch => Some(AutomationMode::Latch),
            Self::AutoDowngradeToRead => Some(AutomationMode::Read),
        }
    }

    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::None => "不降级",
            Self::AutoDowngradeToTouch => "自动降级为Touch",
            Self::AutoDowngradeToLatch => "自动降级为Latch",
            Self::AutoDowngradeToRead => "自动降级为Read",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorKind {
    UserCaptured,
    HeadPunchAnchor,
    GlideStartAnchor,
    GlideEndAnchor,
    TailStopAnchor,
    TrimCommitAnchor,
}

impl AnchorKind {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::UserCaptured => "用户捕获点",
            Self::HeadPunchAnchor => "切入头锚点",
            Self::GlideStartAnchor => "回弹起点锚点",
            Self::GlideEndAnchor => "回弹终点锚点",
            Self::TailStopAnchor => "停止尾锚点",
            Self::TrimCommitAnchor => "微调提交锚点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub sample: u64,
    pub value: f64,
    pub anchor: AnchorKind,
}

impl AutomationPoint {
    pub fn new(sample: u64, value: f64, anchor: AnchorKind) -> Result<Self, AutomationError> {
        if !value.is_finite() {
            return Err(AutomationError::InvalidValue {
                reason: String::from("自动化节点值必须为有限实数"),
            });
        }
        Ok(Self {
            sample,
            value,
            anchor,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueRange {
    pub min: f64,
    pub max: f64,
}

impl ValueRange {
    pub fn new(min: f64, max: f64) -> Result<Self, AutomationError> {
        if !min.is_finite() || !max.is_finite() {
            return Err(AutomationError::InvalidRange {
                reason: String::from("参数值域上下界必须为有限实数"),
            });
        }
        if min >= max {
            return Err(AutomationError::InvalidRange {
                reason: String::from("参数值域下界必须严格小于上界"),
            });
        }
        Ok(Self { min, max })
    }

    pub fn normalized() -> Self {
        Self {
            min: DEFAULT_MIN_VALUE,
            max: DEFAULT_MAX_VALUE,
        }
    }

    pub fn clamp(self, value: f64) -> f64 {
        if value < self.min {
            self.min
        } else if value > self.max {
            self.max
        } else {
            value
        }
    }

    pub fn contains(self, value: f64) -> bool {
        value.is_finite() && value >= self.min - EPSILON && value <= self.max + EPSILON
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlideConfig {
    pub duration_ms: u32,
    pub curve: GlideCurve,
    pub step_samples: u32,
    pub trim_releases_with_glide: bool,
}

impl Default for GlideConfig {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_GLIDE_MS,
            curve: GlideCurve::SCurveSmoothstep,
            step_samples: 64,
            trim_releases_with_glide: true,
        }
    }
}

impl GlideConfig {
    pub fn validate(self) -> Result<(), AutomationError> {
        if self.duration_ms > MAX_GLIDE_MS {
            return Err(AutomationError::InvalidConfig {
                reason: format!(
                    "回弹时长{}毫秒超出上限{}毫秒",
                    self.duration_ms, MAX_GLIDE_MS
                ),
            });
        }
        if self.step_samples == 0 {
            return Err(AutomationError::InvalidConfig {
                reason: String::from("回弹插值步长采样数必须大于零"),
            });
        }
        Ok(())
    }

    pub fn duration_samples(self, sample_rate_hz: u32) -> u64 {
        (u64::from(self.duration_ms) * u64::from(sample_rate_hz)) / 1_000
    }
}

pub fn evaluate_glide_progress(curve: GlideCurve, t: f64) -> Result<f64, AutomationError> {
    if !t.is_finite() {
        return Err(AutomationError::InvalidValue {
            reason: String::from("回弹归一化进度必须为有限实数"),
        });
    }
    let u = t.clamp(0.0, 1.0);
    if u <= 0.0 {
        return Ok(0.0);
    }
    if u >= 1.0 {
        return Ok(1.0);
    }
    let progress = match curve {
        GlideCurve::Linear => u,
        GlideCurve::EaseOutQuad => {
            let inv = 1.0 - u;
            1.0 - inv * inv
        }
        GlideCurve::EaseInOutCubic => {
            if u < 0.5 {
                4.0 * u * u * u
            } else {
                let p = -2.0 * u + 2.0;
                1.0 - (p * p * p) / 2.0
            }
        }
        GlideCurve::SCurveSmoothstep => u * u * (3.0 - 2.0 * u),
        GlideCurve::ExponentialDecay => {
            let k = 5.0_f64;
            let num = 1.0 - (-k * u).exp();
            let den = 1.0 - (-k).exp();
            num / den
        }
    };
    Ok(progress.clamp(0.0, 1.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneConfig {
    pub sample_rate_hz: u32,
    pub range: ValueRange,
    pub default_value: f64,
    pub glide: GlideConfig,
    pub write_safeguard: WriteSafeguardPolicy,
    pub require_write_pass_for_downgrade: bool,
    pub emit_head_anchor_on_punch_in: bool,
}

impl Default for LaneConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            range: ValueRange::normalized(),
            default_value: 0.5,
            glide: GlideConfig::default(),
            write_safeguard: WriteSafeguardPolicy::AutoDowngradeToTouch,
            require_write_pass_for_downgrade: true,
            emit_head_anchor_on_punch_in: true,
        }
    }
}

impl LaneConfig {
    pub fn validate(&self) -> Result<(), AutomationError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(AutomationError::InvalidConfig {
                reason: format!(
                    "采样率{}赫兹不在允许范围{}至{}赫兹内",
                    self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                ),
            });
        }
        if !self.range.contains(self.default_value) {
            return Err(AutomationError::InvalidConfig {
                reason: String::from("默认参数值超出设定值域范围"),
            });
        }
        self.glide.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationError {
    InvalidRange { reason: String },
    InvalidConfig { reason: String },
    InvalidValue { reason: String },
    LaneLocked { lane_id: LaneId },
    LaneAlreadyExists { lane_id: LaneId },
    LaneNotFound { lane_id: LaneId },
    LaneLimitExceeded { limit: usize },
    ClockRegression { previous: u64, requested: u64 },
    InvalidTransition { reason: String },
}

impl fmt::Display for AutomationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { reason } => write!(f, "值域无效：{}", reason),
            Self::InvalidConfig { reason } => write!(f, "配置无效：{}", reason),
            Self::InvalidValue { reason } => write!(f, "数值无效：{}", reason),
            Self::LaneLocked { lane_id } => {
                write!(f, "轨道{}处于只读锁定状态，拒绝写入或切换", lane_id.0)
            }
            Self::LaneAlreadyExists { lane_id } => write!(f, "轨道{}已存在", lane_id.0),
            Self::LaneNotFound { lane_id } => write!(f, "未找到轨道{}", lane_id.0),
            Self::LaneLimitExceeded { limit } => {
                write!(f, "自动化轨道数量已达上限{}", limit)
            }
            Self::ClockRegression {
                previous,
                requested,
            } => write!(
                f,
                "传输时钟回退：当前位置{}，请求位置{}",
                previous, requested
            ),
            Self::InvalidTransition { reason } => write!(f, "非法状态转换：{}", reason),
        }
    }
}

impl Error for AutomationError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditEvent {
    pub sequence: u64,
    pub sample: u64,
    pub lane_id: LaneId,
    pub from_phase: FsmPhase,
    pub to_phase: FsmPhase,
    pub mode_after: AutomationMode,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlideState {
    pub start_sample: u64,
    pub end_sample: u64,
    pub start_value: f64,
    pub target_value: f64,
    pub curve: GlideCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    range: ValueRange,
    default_value: f64,
    points: BTreeMap<u64, AutomationPoint>,
}

impl AutomationLane {
    pub fn new(range: ValueRange, default_value: f64) -> Result<Self, AutomationError> {
        if !range.contains(default_value) {
            return Err(AutomationError::InvalidValue {
                reason: String::from("轨道默认值超出允许值域"),
            });
        }
        Ok(Self {
            range,
            default_value: range.clamp(default_value),
            points: BTreeMap::new(),
        })
    }

    pub fn upsert_point(
        &mut self,
        sample: u64,
        value: f64,
        anchor: AnchorKind,
    ) -> Result<AutomationPoint, AutomationError> {
        if !value.is_finite() {
            return Err(AutomationError::InvalidValue {
                reason: String::from("写入自动化节点时遇到非有限实数"),
            });
        }
        let clamped = self.range.clamp(value);
        let point = AutomationPoint::new(sample, clamped, anchor)?;
        self.points.insert(sample, point);
        Ok(point)
    }

    pub fn point_at(&self, sample: u64) -> Option<AutomationPoint> {
        self.points.get(&sample).copied()
    }

    pub fn points(&self) -> &BTreeMap<u64, AutomationPoint> {
        &self.points
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn tail_anchors(&self) -> Vec<AutomationPoint> {
        self.points
            .values()
            .copied()
            .filter(|pt| pt.anchor == AnchorKind::TailStopAnchor)
            .collect()
    }

    pub fn evaluate(&self, sample: u64) -> f64 {
        if self.points.is_empty() {
            return self.default_value;
        }
        if let Some(exact) = self.points.get(&sample) {
            return exact.value;
        }
        let prev = self.points.range(..sample).next_back().map(|(_, p)| *p);
        let next = self
            .points
            .range((sample.saturating_add(1))..)
            .next()
            .map(|(_, p)| *p);
        match (prev, next) {
            (None, Some(n)) => n.value,
            (Some(p), None) => p.value,
            (Some(p), Some(n)) => {
                let span = n.sample.saturating_sub(p.sample);
                if span == 0 {
                    return n.value;
                }
                let offset = sample.saturating_sub(p.sample);
                let ratio = (offset as f64) / (span as f64);
                let val = p.value + (n.value - p.value) * ratio;
                self.range.clamp(val)
            }
            (None, None) => self.default_value,
        }
    }

    pub fn clear_range(&mut self, start_inclusive: u64, end_inclusive: u64) -> usize {
        if start_inclusive > end_inclusive {
            return 0;
        }
        let to_remove: Vec<u64> = self
            .points
            .range(start_inclusive..=end_inclusive)
            .map(|(k, _)| *k)
            .collect();
        let count = to_remove.len();
        for key in to_remove {
            self.points.remove(&key);
        }
        count
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntegrityReport {
    pub lane_id: LaneId,
    pub point_count: usize,
    pub tail_anchor_count: usize,
    pub is_valid: bool,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAutomationFsm {
    lane_id: LaneId,
    config: LaneConfig,
    mode: AutomationMode,
    phase: FsmPhase,
    playing: bool,
    touched: bool,
    locked: bool,
    current_sample: u64,
    current_output_value: f64,
    held_value: f64,
    trim_offset: f64,
    glide_state: Option<GlideState>,
    write_pass_count: u64,
    write_pass_active_in_transport: bool,
    auto_downgraded: bool,
    last_mode_before_downgrade: Option<AutomationMode>,
    lane: AutomationLane,
    baseline_snapshot: BTreeMap<u64, AutomationPoint>,
    next_event_seq: u64,
    events: Vec<AuditEvent>,
}

impl ChannelAutomationFsm {
    pub fn new(lane_id: LaneId, config: LaneConfig) -> Result<Self, AutomationError> {
        config.validate()?;
        let lane = AutomationLane::new(config.range, config.default_value)?;
        let initial_value = config.range.clamp(config.default_value);
        Ok(Self {
            lane_id,
            config,
            mode: AutomationMode::Read,
            phase: FsmPhase::IdleRead,
            playing: false,
            touched: false,
            locked: false,
            current_sample: 0,
            current_output_value: initial_value,
            held_value: initial_value,
            trim_offset: 0.0,
            glide_state: None,
            write_pass_count: 0,
            write_pass_active_in_transport: false,
            auto_downgraded: false,
            last_mode_before_downgrade: None,
            lane,
            baseline_snapshot: BTreeMap::new(),
            next_event_seq: 1,
            events: Vec::new(),
        })
    }

    pub fn lane_id(&self) -> LaneId {
        self.lane_id
    }

    pub fn config(&self) -> &LaneConfig {
        &self.config
    }

    pub fn mode(&self) -> AutomationMode {
        self.mode
    }

    pub fn phase(&self) -> FsmPhase {
        self.phase
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn is_touched(&self) -> bool {
        self.touched
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn current_sample(&self) -> u64 {
        self.current_sample
    }

    pub fn current_output_value(&self) -> f64 {
        self.current_output_value
    }

    pub fn trim_offset(&self) -> f64 {
        self.trim_offset
    }

    pub fn write_pass_count(&self) -> u64 {
        self.write_pass_count
    }

    pub fn was_auto_downgraded(&self) -> bool {
        self.auto_downgraded
    }

    pub fn last_mode_before_downgrade(&self) -> Option<AutomationMode> {
        self.last_mode_before_downgrade
    }

    pub fn glide_state(&self) -> Option<&GlideState> {
        self.glide_state.as_ref()
    }

    pub fn lane(&self) -> &AutomationLane {
        &self.lane
    }

    pub fn events(&self) -> &[AuditEvent] {
        &self.events
    }

    pub fn seed_point(
        &mut self,
        sample: u64,
        value: f64,
    ) -> Result<AutomationPoint, AutomationError> {
        if self.playing && self.phase.is_recording() {
            return Err(AutomationError::InvalidTransition {
                reason: String::from("正在录制写入时不允许直接注入基准节点"),
            });
        }
        let point = self
            .lane
            .upsert_point(sample, value, AnchorKind::UserCaptured)?;
        self.baseline_snapshot.insert(sample, point);
        if !self.playing {
            self.current_output_value = self.lane.evaluate(self.current_sample);
        }
        Ok(point)
    }

    pub fn set_locked(&mut self, locked: bool) -> Result<(), AutomationError> {
        let from = self.phase;
        if locked && self.playing && self.phase.is_recording() {
            self.finalize_write_with_tail_anchor(self.current_sample)?;
        }
        self.locked = locked;
        if locked {
            self.touched = false;
            self.glide_state = None;
            self.phase = FsmPhase::LockedReadOnly;
            self.record_event(from, self.phase, self.current_sample, "轨道已设为只读锁定");
        } else {
            self.phase = if self.playing && self.mode == AutomationMode::Write {
                FsmPhase::WriteWriting
            } else if self.mode == AutomationMode::Write {
                FsmPhase::WriteArmed
            } else {
                FsmPhase::IdleRead
            };
            self.record_event(from, self.phase, self.current_sample, "轨道已解除只读锁定");
        }
        Ok(())
    }

    pub fn set_mode(&mut self, target: AutomationMode) -> Result<(), AutomationError> {
        if self.locked {
            return Err(AutomationError::LaneLocked {
                lane_id: self.lane_id,
            });
        }
        let from = self.phase;
        if self.mode == target {
            return Ok(());
        }
        if self.playing && self.phase.is_recording() && target == AutomationMode::Read {
            self.finalize_write_with_tail_anchor(self.current_sample)?;
        } else if self.playing && self.phase.is_recording() && target != self.mode {
            self.finalize_write_with_tail_anchor(self.current_sample)?;
        }
        self.mode = target;
        self.auto_downgraded = false;
        self.glide_state = None;
        self.trim_offset = 0.0;

        self.phase = match target {
            AutomationMode::Read => FsmPhase::IdleRead,
            AutomationMode::Write => {
                if self.playing {
                    self.write_pass_active_in_transport = true;
                    self.baseline_snapshot = self.lane.points().clone();
                    self.write_point_internal(
                        self.current_sample,
                        self.held_value,
                        AnchorKind::HeadPunchAnchor,
                    )?;
                    FsmPhase::WriteWriting
                } else {
                    FsmPhase::WriteArmed
                }
            }
            AutomationMode::Touch => {
                if self.playing && self.touched {
                    FsmPhase::TouchWriting
                } else {
                    FsmPhase::IdleRead
                }
            }
            AutomationMode::Latch => {
                if self.playing && self.touched {
                    FsmPhase::LatchWriting
                } else {
                    FsmPhase::IdleRead
                }
            }
            AutomationMode::Trim => {
                if self.playing && self.touched {
                    FsmPhase::TrimWriting
                } else {
                    FsmPhase::IdleRead
                }
            }
        };

        self.record_event(
            from,
            self.phase,
            self.current_sample,
            format!("模式切换至{}", target.as_zh_str()),
        );
        Ok(())
    }

    pub fn rearm_write_mode(&mut self) -> Result<(), AutomationError> {
        if self.locked {
            return Err(AutomationError::LaneLocked {
                lane_id: self.lane_id,
            });
        }
        self.set_mode(AutomationMode::Write)?;
        self.last_mode_before_downgrade = None;
        self.record_event(
            self.phase,
            self.phase,
            self.current_sample,
            "已重新武装Write覆写模式",
        );
        Ok(())
    }

    pub fn transport_play(&mut self, start_sample: u64) -> Result<(), AutomationError> {
        let from = self.phase;
        self.playing = true;
        self.current_sample = start_sample;
        self.glide_state = None;
        self.trim_offset = 0.0;
        self.write_pass_active_in_transport = false;
        self.baseline_snapshot = self.lane.points().clone();
        self.current_output_value = self.evaluate_baseline_or_lane(start_sample);

        if self.locked {
            self.phase = FsmPhase::LockedReadOnly;
            self.record_event(from, self.phase, start_sample, "只读锁定下开始播放");
            return Ok(());
        }

        if self.mode == AutomationMode::Write {
            self.held_value = self.current_output_value;
            self.write_pass_active_in_transport = true;
            if self.config.emit_head_anchor_on_punch_in {
                self.write_point_internal(
                    start_sample,
                    self.held_value,
                    AnchorKind::HeadPunchAnchor,
                )?;
            }
            self.phase = FsmPhase::WriteWriting;
            self.record_event(
                from,
                self.phase,
                start_sample,
                "Write模式随播放自动切入写入",
            );
        } else if self.touched {
            self.phase = match self.mode {
                AutomationMode::Read => FsmPhase::IdleRead,
                AutomationMode::Touch => FsmPhase::TouchWriting,
                AutomationMode::Latch => FsmPhase::LatchWriting,
                AutomationMode::Trim => FsmPhase::TrimWriting,
                AutomationMode::Write => FsmPhase::WriteWriting,
            };
            if self.phase.is_recording() && self.config.emit_head_anchor_on_punch_in {
                self.write_point_internal(
                    start_sample,
                    self.held_value,
                    AnchorKind::HeadPunchAnchor,
                )?;
            }
            self.record_event(from, self.phase, start_sample, "按住推子开始播放并切入写入");
        } else {
            self.phase = FsmPhase::IdleRead;
            self.record_event(from, self.phase, start_sample, "开始播放读取自动化");
        }

        Ok(())
    }

    pub fn touch_fader(&mut self, sample: u64, raw_value: f64) -> Result<f64, AutomationError> {
        self.ensure_monotonic_sample(sample)?;
        if !raw_value.is_finite() {
            return Err(AutomationError::InvalidValue {
                reason: String::from("触摸推子值必须为有限实数"),
            });
        }
        self.current_sample = sample;
        let clamped = self.config.range.clamp(raw_value);
        self.touched = true;
        self.held_value = clamped;

        if self.locked {
            self.current_output_value = self.lane.evaluate(sample);
            return Err(AutomationError::LaneLocked {
                lane_id: self.lane_id,
            });
        }

        if !self.playing || self.mode == AutomationMode::Read {
            self.current_output_value = self.lane.evaluate(sample);
            return Ok(self.current_output_value);
        }

        let from = self.phase;
        self.glide_state = None;

        match self.mode {
            AutomationMode::Read => {
                self.current_output_value = self.lane.evaluate(sample);
            }
            AutomationMode::Touch => {
                if from != FsmPhase::TouchWriting && self.config.emit_head_anchor_on_punch_in {
                    let existing = self.evaluate_baseline_or_lane(sample);
                    self.write_point_internal(sample, existing, AnchorKind::HeadPunchAnchor)?;
                }
                self.write_point_internal(sample, clamped, AnchorKind::UserCaptured)?;
                self.phase = FsmPhase::TouchWriting;
                self.current_output_value = clamped;
                self.record_event(from, self.phase, sample, "Touch模式捕获推子触摸并开始写入");
            }
            AutomationMode::Latch => {
                if from != FsmPhase::LatchWriting && self.config.emit_head_anchor_on_punch_in {
                    let existing = self.evaluate_baseline_or_lane(sample);
                    self.write_point_internal(sample, existing, AnchorKind::HeadPunchAnchor)?;
                }
                self.write_point_internal(sample, clamped, AnchorKind::UserCaptured)?;
                self.phase = FsmPhase::LatchWriting;
                self.current_output_value = clamped;
                self.record_event(from, self.phase, sample, "Latch模式捕获推子触摸并锁存写入");
            }
            AutomationMode::Write => {
                self.write_pass_active_in_transport = true;
                self.write_point_internal(sample, clamped, AnchorKind::UserCaptured)?;
                self.phase = FsmPhase::WriteWriting;
                self.current_output_value = clamped;
                self.record_event(from, self.phase, sample, "Write模式接收推子更新并覆写");
            }
            AutomationMode::Trim => {
                let base_value = self.evaluate_baseline_or_lane(sample);
                let delta = clamped - base_value;
                self.trim_offset = delta;
                let trimmed = self.config.range.clamp(base_value + delta);
                self.write_point_internal(sample, trimmed, AnchorKind::TrimCommitAnchor)?;
                self.phase = FsmPhase::TrimWriting;
                self.current_output_value = trimmed;
                self.record_event(from, self.phase, sample, "Trim模式捕获相对微调偏移并写入");
            }
        }

        Ok(self.current_output_value)
    }

    pub fn move_fader(&mut self, sample: u64, raw_value: f64) -> Result<f64, AutomationError> {
        self.ensure_monotonic_sample(sample)?;
        if !raw_value.is_finite() {
            return Err(AutomationError::InvalidValue {
                reason: String::from("推子移动值必须为有限实数"),
            });
        }
        self.current_sample = sample;
        let clamped = self.config.range.clamp(raw_value);
        self.held_value = clamped;

        if self.locked {
            self.current_output_value = self.lane.evaluate(sample);
            return Ok(self.current_output_value);
        }

        if !self.playing {
            self.current_output_value = self.lane.evaluate(sample);
            return Ok(self.current_output_value);
        }

        match self.phase {
            FsmPhase::TouchWriting | FsmPhase::LatchWriting | FsmPhase::WriteWriting => {
                self.write_point_internal(sample, clamped, AnchorKind::UserCaptured)?;
                self.current_output_value = clamped;
                Ok(clamped)
            }
            FsmPhase::TrimWriting => {
                let base_value = self.evaluate_baseline_or_lane(sample);
                self.trim_offset = clamped - base_value;
                let trimmed = self.config.range.clamp(base_value + self.trim_offset);
                self.write_point_internal(sample, trimmed, AnchorKind::TrimCommitAnchor)?;
                self.current_output_value = trimmed;
                Ok(trimmed)
            }
            FsmPhase::Gliding => self.touch_fader(sample, clamped),
            FsmPhase::IdleRead | FsmPhase::WriteArmed | FsmPhase::LockedReadOnly => {
                self.current_output_value = self.lane.evaluate(sample);
                Ok(self.current_output_value)
            }
        }
    }

    pub fn release_fader(&mut self, sample: u64) -> Result<f64, AutomationError> {
        self.ensure_monotonic_sample(sample)?;
        self.current_sample = sample;
        self.touched = false;

        if self.locked || !self.playing {
            self.current_output_value = self.lane.evaluate(sample);
            return Ok(self.current_output_value);
        }

        let from = self.phase;
        match self.phase {
            FsmPhase::TouchWriting => self.begin_glide(from, sample, "Touch释放进入平滑回弹"),
            FsmPhase::TrimWriting => {
                if self.config.glide.trim_releases_with_glide {
                    self.begin_glide(from, sample, "Trim释放进入平滑回弹")
                } else {
                    self.trim_offset = 0.0;
                    self.phase = FsmPhase::IdleRead;
                    self.current_output_value = self.lane.evaluate(sample);
                    self.record_event(from, self.phase, sample, "Trim释放并立即切回读取");
                    Ok(self.current_output_value)
                }
            }
            FsmPhase::LatchWriting => {
                self.write_point_internal(sample, self.held_value, AnchorKind::UserCaptured)?;
                self.current_output_value = self.held_value;
                self.record_event(from, self.phase, sample, "Latch释放后保持锁存值继续写入");
                Ok(self.held_value)
            }
            FsmPhase::WriteWriting => {
                self.write_point_internal(sample, self.held_value, AnchorKind::UserCaptured)?;
                self.current_output_value = self.held_value;
                self.record_event(from, self.phase, sample, "Write释放后继续覆写当前值");
                Ok(self.held_value)
            }
            _ => {
                self.current_output_value = self.lane.evaluate(sample);
                Ok(self.current_output_value)
            }
        }
    }

    pub fn advance_to(&mut self, sample: u64) -> Result<f64, AutomationError> {
        self.ensure_monotonic_sample(sample)?;
        self.current_sample = sample;

        if !self.playing || self.locked {
            self.current_output_value = self.lane.evaluate(sample);
            return Ok(self.current_output_value);
        }

        match self.phase {
            FsmPhase::Gliding => self.advance_glide(sample),
            FsmPhase::LatchWriting | FsmPhase::WriteWriting => {
                self.write_point_internal(sample, self.held_value, AnchorKind::UserCaptured)?;
                self.current_output_value = self.held_value;
                Ok(self.held_value)
            }
            FsmPhase::TouchWriting => {
                self.write_point_internal(sample, self.held_value, AnchorKind::UserCaptured)?;
                self.current_output_value = self.held_value;
                Ok(self.held_value)
            }
            FsmPhase::TrimWriting => {
                let base_value = self.evaluate_baseline_or_lane(sample);
                let trimmed = self.config.range.clamp(base_value + self.trim_offset);
                self.write_point_internal(sample, trimmed, AnchorKind::TrimCommitAnchor)?;
                self.current_output_value = trimmed;
                Ok(trimmed)
            }
            FsmPhase::IdleRead | FsmPhase::WriteArmed | FsmPhase::LockedReadOnly => {
                self.current_output_value = self.lane.evaluate(sample);
                Ok(self.current_output_value)
            }
        }
    }

    pub fn transport_stop(
        &mut self,
        stop_sample: u64,
    ) -> Result<Option<AutomationPoint>, AutomationError> {
        if stop_sample < self.current_sample {
            return Err(AutomationError::ClockRegression {
                previous: self.current_sample,
                requested: stop_sample,
            });
        }
        self.current_sample = stop_sample;
        let from = self.phase;
        let mut emitted_anchor = None;

        if self.playing && !self.locked && self.phase.is_recording() {
            emitted_anchor = Some(self.finalize_write_with_tail_anchor(stop_sample)?);
        }

        self.playing = false;
        self.touched = false;
        self.glide_state = None;
        self.trim_offset = 0.0;

        let had_write_pass = self.write_pass_active_in_transport;
        self.write_pass_active_in_transport = false;

        if self.mode == AutomationMode::Write && !self.locked {
            if had_write_pass {
                self.write_pass_count = self.write_pass_count.saturating_add(1);
            }
            let should_downgrade = !self.config.require_write_pass_for_downgrade || had_write_pass;
            if should_downgrade
                && let Some(downgraded_mode) = self.config.write_safeguard.target_mode()
            {
                let prev_mode = self.mode;
                self.last_mode_before_downgrade = Some(prev_mode);
                self.mode = downgraded_mode;
                self.auto_downgraded = true;
                self.phase = FsmPhase::IdleRead;
                self.record_event(
                    from,
                    self.phase,
                    stop_sample,
                    format!(
                        "触发Write防误覆写保护：{} -> {}",
                        prev_mode.as_zh_str(),
                        downgraded_mode.as_zh_str()
                    ),
                );
                self.current_output_value = self.lane.evaluate(stop_sample);
                return Ok(emitted_anchor);
            }
        }

        self.phase = if self.locked {
            FsmPhase::LockedReadOnly
        } else if self.mode == AutomationMode::Write {
            FsmPhase::WriteArmed
        } else {
            FsmPhase::IdleRead
        };

        self.record_event(from, self.phase, stop_sample, "播放停止并完成状态收尾");
        self.current_output_value = self.lane.evaluate(stop_sample);
        Ok(emitted_anchor)
    }

    pub fn audit_integrity(&self) -> IntegrityReport {
        let mut issues = Vec::new();
        for (sample_key, pt) in self.lane.points() {
            if *sample_key != pt.sample {
                issues.push(format!(
                    "索引键{}与节点采样位置{}不一致",
                    sample_key, pt.sample
                ));
            }
            if !pt.value.is_finite() {
                issues.push(format!("采样位置{}存在非有限值", pt.sample));
            }
            if !self.config.range.contains(pt.value) {
                issues.push(format!("采样位置{}的节点值{}超出值域", pt.sample, pt.value));
            }
        }
        if !self.playing && self.phase.is_recording() {
            issues.push(String::from("传输已停止但状态机仍处于写入或回弹态"));
        }
        if !self.playing && self.glide_state.is_some() {
            issues.push(String::from("传输已停止但仍残留未清理的回弹状态"));
        }
        if self.locked && self.phase != FsmPhase::LockedReadOnly {
            issues.push(String::from("只读锁定标记与当前状态机阶段不一致"));
        }
        IntegrityReport {
            lane_id: self.lane_id,
            point_count: self.lane.len(),
            tail_anchor_count: self.lane.tail_anchors().len(),
            is_valid: issues.is_empty(),
            issues,
        }
    }

    fn begin_glide(
        &mut self,
        from: FsmPhase,
        sample: u64,
        reason: &str,
    ) -> Result<f64, AutomationError> {
        let start_val = self.current_output_value;
        let duration_samples = self
            .config
            .glide
            .duration_samples(self.config.sample_rate_hz);
        let end_sample = sample.saturating_add(duration_samples);
        let target_val = self.evaluate_baseline_or_lane(end_sample);

        if duration_samples == 0 || (start_val - target_val).abs() <= EPSILON {
            self.write_point_internal(sample, target_val, AnchorKind::GlideEndAnchor)?;
            self.glide_state = None;
            self.trim_offset = 0.0;
            self.phase = FsmPhase::IdleRead;
            self.current_output_value = target_val;
            self.record_event(
                from,
                self.phase,
                sample,
                "回弹时长为零或已贴合目标，直接切回读取",
            );
            return Ok(target_val);
        }

        self.write_point_internal(sample, start_val, AnchorKind::GlideStartAnchor)?;
        self.glide_state = Some(GlideState {
            start_sample: sample,
            end_sample,
            start_value: start_val,
            target_value: target_val,
            curve: self.config.glide.curve,
        });
        self.phase = FsmPhase::Gliding;
        self.current_output_value = start_val;
        self.record_event(from, self.phase, sample, reason);
        Ok(start_val)
    }

    fn advance_glide(&mut self, sample: u64) -> Result<f64, AutomationError> {
        let Some(state) = self.glide_state.clone() else {
            self.phase = FsmPhase::IdleRead;
            let val = self.lane.evaluate(sample);
            self.current_output_value = val;
            return Ok(val);
        };

        let span = state.end_sample.saturating_sub(state.start_sample);
        if span == 0 || sample >= state.end_sample {
            self.write_point_internal(
                state.end_sample,
                state.target_value,
                AnchorKind::GlideEndAnchor,
            )?;
            self.glide_state = None;
            self.trim_offset = 0.0;
            let from = self.phase;
            self.phase = FsmPhase::IdleRead;
            self.current_output_value = state.target_value;
            self.record_event(
                from,
                self.phase,
                state.end_sample,
                "平滑回弹完成，已切回读取",
            );
            return Ok(state.target_value);
        }

        let elapsed = sample.saturating_sub(state.start_sample);
        let t = (elapsed as f64) / (span as f64);
        let progress = evaluate_glide_progress(state.curve, t)?;
        let val = self
            .config
            .range
            .clamp(state.start_value + (state.target_value - state.start_value) * progress);
        self.write_point_internal(sample, val, AnchorKind::UserCaptured)?;
        self.current_output_value = val;
        Ok(val)
    }

    fn finalize_write_with_tail_anchor(
        &mut self,
        stop_sample: u64,
    ) -> Result<AutomationPoint, AutomationError> {
        let anchor_value = if self.phase == FsmPhase::Gliding {
            self.advance_glide(stop_sample)
                .unwrap_or(self.current_output_value)
        } else {
            self.current_output_value
        };
        let point =
            self.lane
                .upsert_point(stop_sample, anchor_value, AnchorKind::TailStopAnchor)?;
        self.record_event(
            self.phase,
            self.phase,
            stop_sample,
            format!("停止时已写入尾锚点，数值={:.4}", point.value),
        );
        Ok(point)
    }

    fn evaluate_baseline_or_lane(&self, sample: u64) -> f64 {
        if self.baseline_snapshot.is_empty() {
            return self.lane.evaluate(sample);
        }
        if let Some(exact) = self.baseline_snapshot.get(&sample) {
            return exact.value;
        }
        let prev = self
            .baseline_snapshot
            .range(..sample)
            .next_back()
            .map(|(_, p)| *p);
        let next = self
            .baseline_snapshot
            .range((sample.saturating_add(1))..)
            .next()
            .map(|(_, p)| *p);
        match (prev, next) {
            (None, Some(n)) => n.value,
            (Some(p), None) => p.value,
            (Some(p), Some(n)) => {
                let span = n.sample.saturating_sub(p.sample);
                if span == 0 {
                    return n.value;
                }
                let offset = sample.saturating_sub(p.sample);
                let ratio = (offset as f64) / (span as f64);
                self.config
                    .range
                    .clamp(p.value + (n.value - p.value) * ratio)
            }
            (None, None) => self.lane.evaluate(sample),
        }
    }

    fn write_point_internal(
        &mut self,
        sample: u64,
        value: f64,
        anchor: AnchorKind,
    ) -> Result<AutomationPoint, AutomationError> {
        self.lane.upsert_point(sample, value, anchor)
    }

    fn ensure_monotonic_sample(&self, sample: u64) -> Result<(), AutomationError> {
        if sample < self.current_sample {
            return Err(AutomationError::ClockRegression {
                previous: self.current_sample,
                requested: sample,
            });
        }
        Ok(())
    }

    fn record_event(
        &mut self,
        from_phase: FsmPhase,
        to_phase: FsmPhase,
        sample: u64,
        detail: impl Into<String>,
    ) {
        if self.events.len() >= MAX_AUDIT_EVENTS {
            self.events.remove(0);
        }
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        self.events.push(AuditEvent {
            sequence: seq,
            sample,
            lane_id: self.lane_id,
            from_phase,
            to_phase,
            mode_after: self.mode,
            detail: detail.into(),
        });
    }
}

#[derive(Debug, Default)]
pub struct AutomationEngine {
    lanes: BTreeMap<LaneId, ChannelAutomationFsm>,
    armed_write_lanes: BTreeSet<LaneId>,
}

impl AutomationEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_lane(&mut self, lane_id: LaneId, config: LaneConfig) -> Result<(), AutomationError> {
        if self.lanes.len() >= MAX_LANES {
            return Err(AutomationError::LaneLimitExceeded { limit: MAX_LANES });
        }
        if self.lanes.contains_key(&lane_id) {
            return Err(AutomationError::LaneAlreadyExists { lane_id });
        }
        let fsm = ChannelAutomationFsm::new(lane_id, config)?;
        self.lanes.insert(lane_id, fsm);
        Ok(())
    }

    pub fn lane(&self, lane_id: LaneId) -> Option<&ChannelAutomationFsm> {
        self.lanes.get(&lane_id)
    }

    pub fn lane_mut(
        &mut self,
        lane_id: LaneId,
    ) -> Result<&mut ChannelAutomationFsm, AutomationError> {
        self.lanes
            .get_mut(&lane_id)
            .ok_or(AutomationError::LaneNotFound { lane_id })
    }

    pub fn set_lane_mode(
        &mut self,
        lane_id: LaneId,
        mode: AutomationMode,
    ) -> Result<(), AutomationError> {
        let lane = self.lane_mut(lane_id)?;
        lane.set_mode(mode)?;
        if mode == AutomationMode::Write {
            self.armed_write_lanes.insert(lane_id);
        } else {
            self.armed_write_lanes.remove(&lane_id);
        }
        Ok(())
    }

    pub fn armed_write_lanes(&self) -> &BTreeSet<LaneId> {
        &self.armed_write_lanes
    }

    pub fn transport_play_all(&mut self, start_sample: u64) -> Result<(), AutomationError> {
        for fsm in self.lanes.values_mut() {
            fsm.transport_play(start_sample)?;
        }
        Ok(())
    }

    pub fn transport_stop_all(
        &mut self,
        stop_sample: u64,
    ) -> Result<BTreeMap<LaneId, Option<AutomationPoint>>, AutomationError> {
        let mut anchors = BTreeMap::new();
        for (id, fsm) in &mut self.lanes {
            let anchor = fsm.transport_stop(stop_sample)?;
            if fsm.mode() != AutomationMode::Write {
                self.armed_write_lanes.remove(id);
            }
            anchors.insert(*id, anchor);
        }
        Ok(anchors)
    }

    pub fn audit_all(&self) -> Vec<IntegrityReport> {
        self.lanes
            .values()
            .map(ChannelAutomationFsm::audit_integrity)
            .collect()
    }
}

#[cfg(test)]
mod tests;
