use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}

impl AutomationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Read => "读取",
            Self::Touch => "触控",
            Self::Latch => "锁存",
            Self::Write => "覆写",
            Self::Trim => "微调",
        }
    }

    pub fn is_writing_capable(self) -> bool {
        !matches!(self, Self::Read)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteStopFallback {
    StayWrite,
    ToTouch,
    ToRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimSubMode {
    TouchTrim,
    LatchTrim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationCurveShape {
    Linear,
    Hold,
    SmoothStep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LaneWriteState {
    Idle,
    Armed,
    Writing,
    GlidingBack {
        start_tick: u64,
        end_tick: u64,
        start_value: f64,
        target_value: f64,
    },
    Latched {
        held_value: f64,
    },
    PreviewHeld {
        candidate_value: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationErrorCode {
    ParamNotFound,
    ParamAlreadyRegistered,
    InvalidConfig,
    InvalidRange,
    NonFiniteValue,
    InvalidGlideTime,
    InvalidTickOrder,
    TransportNotPlaying,
    PreviewNotActive,
    PreviewAlreadyActive,
    ModeMismatch,
    EmptySelection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationError {
    pub code: AutomationErrorCode,
    pub message: String,
}

impl AutomationError {
    pub fn new(code: AutomationErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for AutomationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AutomationError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
    pub shape: AutomationCurveShape,
}

impl AutomationPoint {
    pub fn new(
        tick: u64,
        value: f64,
        shape: AutomationCurveShape,
    ) -> Result<Self, AutomationError> {
        if !value.is_finite() {
            return Err(AutomationError::new(
                AutomationErrorCode::NonFiniteValue,
                "自动化断点数值必须为有限浮点数",
            ));
        }
        Ok(Self { tick, value, shape })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    pub param_id: u64,
    pub name: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub glide_back_ticks: u64,
    pub mode: AutomationMode,
    pub trim_sub_mode: TrimSubMode,
}

impl ParamSpec {
    pub fn validate(&self, glide_config: &GlideBackConfig) -> Result<(), AutomationError> {
        if self.name.trim().is_empty() {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidConfig,
                "参数名称不能为空",
            ));
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(AutomationError::new(
                AutomationErrorCode::NonFiniteValue,
                "参数范围与默认值必须为有限浮点数",
            ));
        }
        if self.max_value <= self.min_value {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidRange,
                "参数最大值必须严格大于最小值",
            ));
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidRange,
                "参数默认值必须位于最小值与最大值之间",
            ));
        }
        if self.glide_back_ticks < glide_config.min_glide_ticks
            || self.glide_back_ticks > glide_config.max_glide_ticks
        {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidGlideTime,
                "松手回滑时间超出允许范围",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlideBackConfig {
    pub default_glide_ticks: u64,
    pub glide_curve: AutomationCurveShape,
    pub min_glide_ticks: u64,
    pub max_glide_ticks: u64,
}

impl Default for GlideBackConfig {
    fn default() -> Self {
        Self {
            default_glide_ticks: 240,
            glide_curve: AutomationCurveShape::Linear,
            min_glide_ticks: 0,
            max_glide_ticks: 38400,
        }
    }
}

impl GlideBackConfig {
    pub fn validate(&self) -> Result<(), AutomationError> {
        if self.max_glide_ticks < self.min_glide_ticks {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidGlideTime,
                "松手回滑最大时间不能小于最小时间",
            ));
        }
        if self.default_glide_ticks < self.min_glide_ticks
            || self.default_glide_ticks > self.max_glide_ticks
        {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidGlideTime,
                "默认松手回滑时间必须位于允许区间内",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationEngineConfig {
    pub sample_rate_hz: u32,
    pub ppq: u32,
    pub bpm: f64,
    pub write_stop_fallback: WriteStopFallback,
    pub glide_config: GlideBackConfig,
    pub auto_commit_on_stop: bool,
    pub auto_discard_preview_on_stop: bool,
}

impl Default for AutomationEngineConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            ppq: 960,
            bpm: 120.0,
            write_stop_fallback: WriteStopFallback::ToTouch,
            glide_config: GlideBackConfig::default(),
            auto_commit_on_stop: true,
            auto_discard_preview_on_stop: false,
        }
    }
}

impl AutomationEngineConfig {
    pub fn validate(&self) -> Result<(), AutomationError> {
        if self.sample_rate_hz == 0 {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidConfig,
                "采样率必须大于零",
            ));
        }
        if self.ppq == 0 {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidConfig,
                "每拍时钟数必须大于零",
            ));
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidConfig,
                "速度必须为正的有限浮点数",
            ));
        }
        self.glide_config.validate()?;
        Ok(())
    }

    pub fn ms_to_ticks(&self, ms: f64) -> Result<u64, AutomationError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidGlideTime,
                "毫秒时间必须为非负有限浮点数",
            ));
        }
        let ticks_per_sec = (self.bpm / 60.0) * f64::from(self.ppq);
        let raw = ticks_per_sec * (ms / 1000.0);
        if !raw.is_finite() || raw < 0.0 {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidGlideTime,
                "时间换算结果超出有效范围",
            ));
        }
        Ok(raw.round() as u64)
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> Result<f64, AutomationError> {
        self.validate()?;
        let ticks_per_sec = (self.bpm / 60.0) * f64::from(self.ppq);
        Ok((ticks as f64 / ticks_per_sec) * 1000.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewEntry {
    pub param_id: u64,
    pub baseline_value: f64,
    pub candidate_value: f64,
    pub delta: f64,
    pub start_tick: u64,
    pub last_tick: u64,
    pub is_trim: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub spec: ParamSpec,
    pub points: BTreeMap<u64, AutomationPoint>,
    pub state: LaneWriteState,
    pub is_touched: bool,
    pub live_value: f64,
    pub active_delta: f64,
    pub active_segment: Vec<AutomationPoint>,
    pub segment_start_tick: Option<u64>,
}

impl AutomationLane {
    pub fn clamp_value(&self, value: f64) -> f64 {
        value.clamp(self.spec.min_value, self.spec.max_value)
    }

    pub fn evaluate_baseline(&self, tick: u64) -> f64 {
        if self.points.is_empty() {
            return self.spec.default_value;
        }
        if let Some(exact) = self.points.get(&tick) {
            return self.clamp_value(exact.value);
        }
        let prev = self.points.range(..tick).next_back().map(|(_, p)| *p);
        let next = self.points.range(tick..).next().map(|(_, p)| *p);
        match (prev, next) {
            (None, Some(n)) => self.clamp_value(n.value),
            (Some(p), None) => self.clamp_value(p.value),
            (Some(p), Some(n)) => {
                if n.tick <= p.tick {
                    return self.clamp_value(p.value);
                }
                let t = (tick - p.tick) as f64 / (n.tick - p.tick) as f64;
                self.clamp_value(interpolate(p.value, n.value, t, p.shape))
            }
            (None, None) => self.spec.default_value,
        }
    }

    fn record_point(&mut self, tick: u64, value: f64, shape: AutomationCurveShape) {
        let clamped = self.clamp_value(value);
        if self.segment_start_tick.is_none() {
            self.segment_start_tick = Some(tick);
        }
        if let Some(last) = self.active_segment.last_mut() {
            if last.tick == tick {
                last.value = clamped;
                last.shape = shape;
                return;
            }
        }
        self.active_segment.push(AutomationPoint {
            tick,
            value: clamped,
            shape,
        });
    }

    fn flush_segment(&mut self) -> usize {
        if self.active_segment.is_empty() {
            self.segment_start_tick = None;
            return 0;
        }
        let mut count = 0usize;
        for pt in self.active_segment.drain(..) {
            self.points.insert(pt.tick, pt);
            count += 1;
        }
        self.segment_start_tick = None;
        count
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitReport {
    pub stop_tick: u64,
    pub committed_params: BTreeSet<u64>,
    pub committed_points: usize,
    pub flushed_segments: usize,
    pub fallback_params: BTreeSet<u64>,
    pub discarded_previews: usize,
}

impl CommitReport {
    fn empty(stop_tick: u64) -> Self {
        Self {
            stop_tick,
            committed_params: BTreeSet::new(),
            committed_points: 0,
            flushed_segments: 0,
            fallback_params: BTreeSet::new(),
            discarded_previews: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportSnapshot {
    pub is_playing: bool,
    pub current_tick: u64,
    pub preview_active: bool,
    pub preview_start_tick: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionEvent {
    pub tick: u64,
    pub param_id: u64,
    pub from_mode: AutomationMode,
    pub to_mode: AutomationMode,
    pub live_value: f64,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct AutomationStateMachine {
    config: AutomationEngineConfig,
    lanes: BTreeMap<u64, AutomationLane>,
    previews: BTreeMap<u64, PreviewEntry>,
    transport: TransportSnapshot,
    transitions: Vec<TransitionEvent>,
}

impl AutomationStateMachine {
    pub fn new(config: AutomationEngineConfig) -> Result<Self, AutomationError> {
        config.validate()?;
        Ok(Self {
            config,
            lanes: BTreeMap::new(),
            previews: BTreeMap::new(),
            transport: TransportSnapshot {
                is_playing: false,
                current_tick: 0,
                preview_active: false,
                preview_start_tick: None,
            },
            transitions: Vec::new(),
        })
    }

    pub fn config(&self) -> &AutomationEngineConfig {
        &self.config
    }

    pub fn transport(&self) -> &TransportSnapshot {
        &self.transport
    }

    pub fn lane(&self, param_id: u64) -> Option<&AutomationLane> {
        self.lanes.get(&param_id)
    }

    pub fn preview_entry(&self, param_id: u64) -> Option<&PreviewEntry> {
        self.previews.get(&param_id)
    }

    pub fn transition_log(&self) -> &[TransitionEvent] {
        &self.transitions
    }

    pub fn active_param_ids(&self) -> BTreeSet<u64> {
        self.lanes
            .iter()
            .filter(|(_, lane)| !matches!(lane.state, LaneWriteState::Idle))
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn committed_points(&self, param_id: u64) -> Result<Vec<AutomationPoint>, AutomationError> {
        let lane = self.get_lane(param_id)?;
        Ok(lane.points.values().copied().collect())
    }

    pub fn register_param(
        &mut self,
        spec: ParamSpec,
        initial_points: Vec<AutomationPoint>,
    ) -> Result<(), AutomationError> {
        spec.validate(&self.config.glide_config)?;
        if self.lanes.contains_key(&spec.param_id) {
            return Err(AutomationError::new(
                AutomationErrorCode::ParamAlreadyRegistered,
                format!("参数 {} 已注册，禁止重复登记", spec.param_id),
            ));
        }
        let mut points = BTreeMap::new();
        for pt in initial_points {
            if !pt.value.is_finite() {
                return Err(AutomationError::new(
                    AutomationErrorCode::NonFiniteValue,
                    "初始自动化断点存在非有限数值",
                ));
            }
            let clamped = pt.value.clamp(spec.min_value, spec.max_value);
            points.insert(
                pt.tick,
                AutomationPoint {
                    tick: pt.tick,
                    value: clamped,
                    shape: pt.shape,
                },
            );
        }
        let default_value = spec.default_value;
        let state = if self.transport.is_playing && spec.mode == AutomationMode::Write {
            LaneWriteState::Armed
        } else {
            LaneWriteState::Idle
        };
        let param_id = spec.param_id;
        let lane = AutomationLane {
            spec,
            points,
            state,
            is_touched: false,
            live_value: default_value,
            active_delta: 0.0,
            active_segment: Vec::new(),
            segment_start_tick: None,
        };
        let initial_live = lane.evaluate_baseline(self.transport.current_tick);
        let mut lane = lane;
        lane.live_value = initial_live;
        self.lanes.insert(param_id, lane);
        Ok(())
    }

    pub fn set_mode(&mut self, param_id: u64, mode: AutomationMode) -> Result<(), AutomationError> {
        let tick = self.transport.current_tick;
        let is_playing = self.transport.is_playing;
        let (from_mode, live_value) = {
            let lane = self.get_lane_mut(param_id)?;
            let from_mode = lane.spec.mode;
            lane.spec.mode = mode;
            if mode == AutomationMode::Read {
                lane.is_touched = false;
                lane.active_delta = 0.0;
                lane.active_segment.clear();
                lane.segment_start_tick = None;
                lane.state = LaneWriteState::Idle;
                lane.live_value = lane.evaluate_baseline(tick);
            } else if is_playing && mode == AutomationMode::Write {
                lane.state = LaneWriteState::Writing;
                lane.record_point(tick, lane.live_value, AutomationCurveShape::Linear);
            } else if is_playing && matches!(lane.state, LaneWriteState::Idle) {
                lane.state = LaneWriteState::Armed;
            }
            (from_mode, lane.live_value)
        };
        if from_mode != mode {
            self.transitions.push(TransitionEvent {
                tick,
                param_id,
                from_mode,
                to_mode: mode,
                live_value,
                detail: format!("模式切换：{} -> {}", from_mode.label_zh(), mode.label_zh()),
            });
        }
        Ok(())
    }

    pub fn set_trim_sub_mode(
        &mut self,
        param_id: u64,
        sub_mode: TrimSubMode,
    ) -> Result<(), AutomationError> {
        let lane = self.get_lane_mut(param_id)?;
        lane.spec.trim_sub_mode = sub_mode;
        Ok(())
    }

    pub fn set_glide_back_ticks(
        &mut self,
        param_id: u64,
        ticks: u64,
    ) -> Result<(), AutomationError> {
        let min_t = self.config.glide_config.min_glide_ticks;
        let max_t = self.config.glide_config.max_glide_ticks;
        if ticks < min_t || ticks > max_t {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidGlideTime,
                "松手回滑时间超出配置允许范围",
            ));
        }
        let lane = self.get_lane_mut(param_id)?;
        lane.spec.glide_back_ticks = ticks;
        Ok(())
    }

    pub fn set_glide_back_ms(&mut self, param_id: u64, ms: f64) -> Result<(), AutomationError> {
        let ticks = self.config.ms_to_ticks(ms)?;
        self.set_glide_back_ticks(param_id, ticks)
    }

    pub fn start_transport(&mut self, start_tick: u64) -> Result<(), AutomationError> {
        self.transport.is_playing = true;
        self.transport.current_tick = start_tick;
        for lane in self.lanes.values_mut() {
            let base = lane.evaluate_baseline(start_tick);
            lane.live_value = base;
            lane.is_touched = false;
            lane.active_delta = 0.0;
            lane.active_segment.clear();
            lane.segment_start_tick = None;
            match lane.spec.mode {
                AutomationMode::Read => {
                    lane.state = LaneWriteState::Idle;
                }
                AutomationMode::Write => {
                    lane.state = LaneWriteState::Writing;
                    lane.record_point(start_tick, base, AutomationCurveShape::Linear);
                }
                AutomationMode::Touch | AutomationMode::Latch | AutomationMode::Trim => {
                    lane.state = LaneWriteState::Armed;
                }
            }
        }
        Ok(())
    }

    pub fn advance_to(&mut self, tick: u64) -> Result<BTreeMap<u64, f64>, AutomationError> {
        if !self.transport.is_playing {
            return Err(AutomationError::new(
                AutomationErrorCode::TransportNotPlaying,
                "走带未启动，无法推进自动化时钟",
            ));
        }
        if tick < self.transport.current_tick {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidTickOrder,
                "目标时钟位置不能早于当前走带位置",
            ));
        }
        self.transport.current_tick = tick;
        let glide_curve = self.config.glide_config.glide_curve;
        let preview_active = self.transport.preview_active;
        let mut outputs = BTreeMap::new();
        for (param_id, lane) in self.lanes.iter_mut() {
            let baseline = lane.evaluate_baseline(tick);
            let value = match lane.state {
                LaneWriteState::Idle | LaneWriteState::Armed => baseline,
                LaneWriteState::Writing => {
                    let current = match lane.spec.mode {
                        AutomationMode::Trim => lane.clamp_value(baseline + lane.active_delta),
                        _ => lane.live_value,
                    };
                    if preview_active {
                        if let Some(entry) = self.previews.get_mut(param_id) {
                            entry.baseline_value = baseline;
                            entry.candidate_value = current;
                            entry.delta = lane.active_delta;
                            entry.last_tick = tick;
                        }
                    } else {
                        lane.record_point(tick, current, AutomationCurveShape::Linear);
                    }
                    current
                }
                LaneWriteState::Latched { held_value } => {
                    let current = match lane.spec.mode {
                        AutomationMode::Trim => lane.clamp_value(baseline + lane.active_delta),
                        _ => held_value,
                    };
                    if preview_active {
                        if let Some(entry) = self.previews.get_mut(param_id) {
                            entry.baseline_value = baseline;
                            entry.candidate_value = current;
                            entry.delta = lane.active_delta;
                            entry.last_tick = tick;
                        }
                    } else {
                        lane.record_point(tick, current, AutomationCurveShape::Linear);
                    }
                    current
                }
                LaneWriteState::PreviewHeld { candidate_value } => {
                    if let Some(entry) = self.previews.get_mut(param_id) {
                        entry.baseline_value = baseline;
                        entry.candidate_value = candidate_value;
                        entry.last_tick = tick;
                    }
                    candidate_value
                }
                LaneWriteState::GlidingBack {
                    start_tick,
                    end_tick,
                    start_value,
                    target_value: _,
                } => {
                    let target = baseline;
                    if tick >= end_tick || end_tick <= start_tick {
                        if !preview_active {
                            lane.record_point(end_tick, target, AutomationCurveShape::Linear);
                            lane.flush_segment();
                        }
                        lane.active_delta = 0.0;
                        lane.state = LaneWriteState::Armed;
                        target
                    } else {
                        let t = (tick - start_tick) as f64 / (end_tick - start_tick) as f64;
                        let val =
                            lane.clamp_value(interpolate(start_value, target, t, glide_curve));
                        if !preview_active {
                            lane.record_point(tick, val, glide_curve);
                        }
                        val
                    }
                }
            };
            lane.live_value = value;
            outputs.insert(*param_id, value);
        }
        Ok(outputs)
    }

    pub fn touch_param(
        &mut self,
        param_id: u64,
        tick: u64,
        value: f64,
    ) -> Result<f64, AutomationError> {
        self.ensure_playing_and_monotonic(tick)?;
        ensure_finite(value, "触控参数值必须为有限浮点数")?;
        let preview_active = self.transport.preview_active;
        let lane = self.get_lane_mut(param_id)?;
        let baseline = lane.evaluate_baseline(tick);
        let clamped = lane.clamp_value(value);
        match lane.spec.mode {
            AutomationMode::Read => {
                lane.live_value = baseline;
                Ok(baseline)
            }
            AutomationMode::Touch | AutomationMode::Latch | AutomationMode::Write => {
                lane.is_touched = true;
                lane.live_value = clamped;
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: clamped,
                    };
                    self.previews.insert(
                        param_id,
                        PreviewEntry {
                            param_id,
                            baseline_value: baseline,
                            candidate_value: clamped,
                            delta: clamped - baseline,
                            start_tick: tick,
                            last_tick: tick,
                            is_trim: false,
                        },
                    );
                } else {
                    lane.state = LaneWriteState::Writing;
                    lane.record_point(tick, clamped, AutomationCurveShape::Linear);
                }
                Ok(clamped)
            }
            AutomationMode::Trim => {
                lane.is_touched = true;
                let delta = clamped - baseline;
                lane.active_delta = delta;
                lane.live_value = clamped;
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: clamped,
                    };
                    self.previews.insert(
                        param_id,
                        PreviewEntry {
                            param_id,
                            baseline_value: baseline,
                            candidate_value: clamped,
                            delta,
                            start_tick: tick,
                            last_tick: tick,
                            is_trim: true,
                        },
                    );
                } else {
                    lane.state = LaneWriteState::Writing;
                    lane.record_point(tick, clamped, AutomationCurveShape::Linear);
                }
                Ok(clamped)
            }
        }
    }

    pub fn move_param(
        &mut self,
        param_id: u64,
        tick: u64,
        value: f64,
    ) -> Result<f64, AutomationError> {
        self.ensure_playing_and_monotonic(tick)?;
        ensure_finite(value, "移动参数值必须为有限浮点数")?;
        let preview_active = self.transport.preview_active;
        let lane = self.get_lane_mut(param_id)?;
        let baseline = lane.evaluate_baseline(tick);
        let clamped = lane.clamp_value(value);
        match lane.spec.mode {
            AutomationMode::Read => {
                lane.live_value = baseline;
                Ok(baseline)
            }
            AutomationMode::Touch | AutomationMode::Latch | AutomationMode::Write => {
                if !lane.is_touched
                    && !matches!(
                        lane.state,
                        LaneWriteState::Writing
                            | LaneWriteState::Latched { .. }
                            | LaneWriteState::PreviewHeld { .. }
                    )
                {
                    lane.is_touched = true;
                }
                lane.live_value = clamped;
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: clamped,
                    };
                    let entry = self
                        .previews
                        .entry(param_id)
                        .or_insert_with(|| PreviewEntry {
                            param_id,
                            baseline_value: baseline,
                            candidate_value: clamped,
                            delta: clamped - baseline,
                            start_tick: tick,
                            last_tick: tick,
                            is_trim: false,
                        });
                    entry.baseline_value = baseline;
                    entry.candidate_value = clamped;
                    entry.delta = clamped - baseline;
                    entry.last_tick = tick;
                } else {
                    lane.state = LaneWriteState::Writing;
                    lane.record_point(tick, clamped, AutomationCurveShape::Linear);
                }
                Ok(clamped)
            }
            AutomationMode::Trim => {
                let delta = clamped - baseline;
                lane.active_delta = delta;
                lane.live_value = clamped;
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: clamped,
                    };
                    let entry = self
                        .previews
                        .entry(param_id)
                        .or_insert_with(|| PreviewEntry {
                            param_id,
                            baseline_value: baseline,
                            candidate_value: clamped,
                            delta,
                            start_tick: tick,
                            last_tick: tick,
                            is_trim: true,
                        });
                    entry.baseline_value = baseline;
                    entry.candidate_value = clamped;
                    entry.delta = delta;
                    entry.last_tick = tick;
                } else {
                    lane.state = LaneWriteState::Writing;
                    lane.record_point(tick, clamped, AutomationCurveShape::Linear);
                }
                Ok(clamped)
            }
        }
    }

    pub fn release_param(&mut self, param_id: u64, tick: u64) -> Result<f64, AutomationError> {
        self.ensure_playing_and_monotonic(tick)?;
        let preview_active = self.transport.preview_active;
        let glide_curve = self.config.glide_config.glide_curve;
        let lane = self.get_lane_mut(param_id)?;
        lane.is_touched = false;
        let baseline = lane.evaluate_baseline(tick);
        match lane.spec.mode {
            AutomationMode::Read => {
                lane.state = LaneWriteState::Idle;
                lane.live_value = baseline;
                Ok(baseline)
            }
            AutomationMode::Touch => {
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: lane.live_value,
                    };
                    Ok(lane.live_value)
                } else {
                    let start_val = lane.live_value;
                    let glide_ticks = lane.spec.glide_back_ticks;
                    if glide_ticks == 0 {
                        lane.record_point(tick, baseline, AutomationCurveShape::Linear);
                        lane.flush_segment();
                        lane.state = LaneWriteState::Armed;
                        lane.live_value = baseline;
                        Ok(baseline)
                    } else {
                        let end_tick = tick.saturating_add(glide_ticks);
                        lane.record_point(tick, start_val, glide_curve);
                        lane.state = LaneWriteState::GlidingBack {
                            start_tick: tick,
                            end_tick,
                            start_value: start_val,
                            target_value: baseline,
                        };
                        Ok(start_val)
                    }
                }
            }
            AutomationMode::Latch => {
                let held = lane.live_value;
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: held,
                    };
                } else {
                    lane.record_point(tick, held, AutomationCurveShape::Linear);
                    lane.state = LaneWriteState::Latched { held_value: held };
                }
                Ok(held)
            }
            AutomationMode::Write => {
                let current = lane.live_value;
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: current,
                    };
                } else {
                    lane.record_point(tick, current, AutomationCurveShape::Linear);
                    lane.state = LaneWriteState::Writing;
                }
                Ok(current)
            }
            AutomationMode::Trim => {
                let current = lane.clamp_value(baseline + lane.active_delta);
                if preview_active {
                    lane.state = LaneWriteState::PreviewHeld {
                        candidate_value: current,
                    };
                    lane.live_value = current;
                    Ok(current)
                } else {
                    match lane.spec.trim_sub_mode {
                        TrimSubMode::TouchTrim => {
                            let glide_ticks = lane.spec.glide_back_ticks;
                            if glide_ticks == 0 {
                                lane.record_point(tick, baseline, AutomationCurveShape::Linear);
                                lane.flush_segment();
                                lane.active_delta = 0.0;
                                lane.state = LaneWriteState::Armed;
                                lane.live_value = baseline;
                                Ok(baseline)
                            } else {
                                let end_tick = tick.saturating_add(glide_ticks);
                                lane.record_point(tick, current, glide_curve);
                                lane.state = LaneWriteState::GlidingBack {
                                    start_tick: tick,
                                    end_tick,
                                    start_value: current,
                                    target_value: baseline,
                                };
                                lane.live_value = current;
                                Ok(current)
                            }
                        }
                        TrimSubMode::LatchTrim => {
                            lane.record_point(tick, current, AutomationCurveShape::Linear);
                            lane.state = LaneWriteState::Latched {
                                held_value: current,
                            };
                            lane.live_value = current;
                            Ok(current)
                        }
                    }
                }
            }
        }
    }

    pub fn unlatch_param(&mut self, param_id: u64, tick: u64) -> Result<f64, AutomationError> {
        self.ensure_playing_and_monotonic(tick)?;
        let lane = self.get_lane_mut(param_id)?;
        if !matches!(lane.spec.mode, AutomationMode::Latch | AutomationMode::Trim) {
            return Err(AutomationError::new(
                AutomationErrorCode::ModeMismatch,
                "仅锁存或微调模式支持解除锁存",
            ));
        }
        let baseline = lane.evaluate_baseline(tick);
        if matches!(lane.state, LaneWriteState::Latched { .. }) {
            lane.record_point(tick, lane.live_value, AutomationCurveShape::Linear);
            lane.flush_segment();
        }
        lane.active_delta = 0.0;
        lane.is_touched = false;
        lane.state = LaneWriteState::Armed;
        lane.live_value = baseline;
        Ok(baseline)
    }

    pub fn begin_preview(&mut self, tick: u64) -> Result<(), AutomationError> {
        if self.transport.preview_active {
            return Err(AutomationError::new(
                AutomationErrorCode::PreviewAlreadyActive,
                "预览模式已处于激活状态",
            ));
        }
        self.transport.preview_active = true;
        self.transport.preview_start_tick = Some(tick);
        self.previews.clear();
        Ok(())
    }

    pub fn commit_preview_all(&mut self, end_tick: u64) -> Result<CommitReport, AutomationError> {
        if !self.transport.preview_active {
            return Err(AutomationError::new(
                AutomationErrorCode::PreviewNotActive,
                "当前未处于预览模式，无法提交预览",
            ));
        }
        let all_ids: BTreeSet<u64> = self.previews.keys().copied().collect();
        let report = self.commit_preview_internal(&all_ids, end_tick, true)?;
        Ok(report)
    }

    pub fn commit_preview_selected(
        &mut self,
        param_ids: &BTreeSet<u64>,
        end_tick: u64,
    ) -> Result<CommitReport, AutomationError> {
        if !self.transport.preview_active {
            return Err(AutomationError::new(
                AutomationErrorCode::PreviewNotActive,
                "当前未处于预览模式，无法提交所选预览",
            ));
        }
        if param_ids.is_empty() {
            return Err(AutomationError::new(
                AutomationErrorCode::EmptySelection,
                "提交预览的参数集合不能为空",
            ));
        }
        let report = self.commit_preview_internal(param_ids, end_tick, false)?;
        if self.previews.is_empty() {
            self.transport.preview_active = false;
            self.transport.preview_start_tick = None;
        }
        Ok(report)
    }

    fn commit_preview_internal(
        &mut self,
        param_ids: &BTreeSet<u64>,
        end_tick: u64,
        close_preview: bool,
    ) -> Result<CommitReport, AutomationError> {
        let mut report = CommitReport::empty(end_tick);
        for param_id in param_ids {
            let entry = match self.previews.remove(param_id) {
                Some(item) => item,
                None => continue,
            };
            let lane = match self.lanes.get_mut(param_id) {
                Some(l) => l,
                None => continue,
            };
            let start_tick = entry.start_tick;
            let commit_end = end_tick.max(entry.last_tick).max(start_tick);
            if entry.is_trim {
                let mut affected_ticks = BTreeSet::new();
                affected_ticks.insert(start_tick);
                affected_ticks.insert(commit_end);
                for existing_tick in lane.points.range(start_tick..=commit_end).map(|(t, _)| *t) {
                    affected_ticks.insert(existing_tick);
                }
                let mut updates = Vec::with_capacity(affected_ticks.len());
                for t in affected_ticks {
                    let base = lane.evaluate_baseline(t);
                    let merged = lane.clamp_value(base + entry.delta);
                    updates.push(AutomationPoint {
                        tick: t,
                        value: merged,
                        shape: AutomationCurveShape::Linear,
                    });
                }
                for pt in updates {
                    lane.points.insert(pt.tick, pt);
                    report.committed_points += 1;
                }
                lane.active_delta = 0.0;
                lane.live_value = lane.evaluate_baseline(commit_end);
            } else {
                let val = lane.clamp_value(entry.candidate_value);
                lane.points.insert(
                    start_tick,
                    AutomationPoint {
                        tick: start_tick,
                        value: val,
                        shape: AutomationCurveShape::Linear,
                    },
                );
                report.committed_points += 1;
                if commit_end > start_tick {
                    lane.points.insert(
                        commit_end,
                        AutomationPoint {
                            tick: commit_end,
                            value: val,
                            shape: AutomationCurveShape::Linear,
                        },
                    );
                    report.committed_points += 1;
                }
                lane.live_value = val;
            }
            lane.is_touched = false;
            lane.state = if self.transport.is_playing && lane.spec.mode.is_writing_capable() {
                LaneWriteState::Armed
            } else {
                LaneWriteState::Idle
            };
            report.committed_params.insert(*param_id);
            report.flushed_segments += 1;
        }
        if close_preview {
            self.transport.preview_active = false;
            self.transport.preview_start_tick = None;
        }
        Ok(report)
    }

    pub fn discard_preview_all(&mut self) -> Result<usize, AutomationError> {
        if !self.transport.preview_active {
            return Err(AutomationError::new(
                AutomationErrorCode::PreviewNotActive,
                "当前未处于预览模式，无法放弃预览",
            ));
        }
        let all_ids: BTreeSet<u64> = self.previews.keys().copied().collect();
        let discarded = self.discard_preview_internal(&all_ids);
        self.transport.preview_active = false;
        self.transport.preview_start_tick = None;
        Ok(discarded)
    }

    pub fn discard_preview_selected(
        &mut self,
        param_ids: &BTreeSet<u64>,
    ) -> Result<usize, AutomationError> {
        if !self.transport.preview_active {
            return Err(AutomationError::new(
                AutomationErrorCode::PreviewNotActive,
                "当前未处于预览模式，无法放弃所选预览",
            ));
        }
        if param_ids.is_empty() {
            return Err(AutomationError::new(
                AutomationErrorCode::EmptySelection,
                "放弃预览的参数集合不能为空",
            ));
        }
        let discarded = self.discard_preview_internal(param_ids);
        if self.previews.is_empty() {
            self.transport.preview_active = false;
            self.transport.preview_start_tick = None;
        }
        Ok(discarded)
    }

    fn discard_preview_internal(&mut self, param_ids: &BTreeSet<u64>) -> usize {
        let tick = self.transport.current_tick;
        let is_playing = self.transport.is_playing;
        let mut count = 0usize;
        for param_id in param_ids {
            if self.previews.remove(param_id).is_some() {
                count += 1;
            }
            if let Some(lane) = self.lanes.get_mut(param_id) {
                lane.active_delta = 0.0;
                lane.is_touched = false;
                lane.live_value = lane.evaluate_baseline(tick);
                lane.state = if is_playing && lane.spec.mode.is_writing_capable() {
                    LaneWriteState::Armed
                } else {
                    LaneWriteState::Idle
                };
            }
        }
        count
    }

    pub fn stop_transport(&mut self, stop_tick: u64) -> Result<CommitReport, AutomationError> {
        if stop_tick < self.transport.current_tick {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidTickOrder,
                "停止走带时钟位置不能早于当前位置",
            ));
        }
        self.transport.is_playing = false;
        self.transport.current_tick = stop_tick;
        let mut report = CommitReport::empty(stop_tick);
        let fallback = self.config.write_stop_fallback;
        let auto_commit = self.config.auto_commit_on_stop;
        let auto_discard_preview = self.config.auto_discard_preview_on_stop;
        let mut pending_transitions = Vec::new();
        for (param_id, lane) in self.lanes.iter_mut() {
            if auto_commit && !lane.active_segment.is_empty() {
                let baseline = lane.evaluate_baseline(stop_tick);
                let terminal = match lane.state {
                    LaneWriteState::GlidingBack { .. } => baseline,
                    LaneWriteState::Latched { held_value } => held_value,
                    LaneWriteState::Writing => lane.live_value,
                    _ => lane.live_value,
                };
                lane.record_point(stop_tick, terminal, AutomationCurveShape::Linear);
                let flushed = lane.flush_segment();
                if flushed > 0 {
                    report.committed_params.insert(*param_id);
                    report.committed_points += flushed;
                    report.flushed_segments += 1;
                }
            } else {
                lane.active_segment.clear();
                lane.segment_start_tick = None;
            }
            if lane.spec.mode == AutomationMode::Write {
                let next_mode = match fallback {
                    WriteStopFallback::StayWrite => AutomationMode::Write,
                    WriteStopFallback::ToTouch => AutomationMode::Touch,
                    WriteStopFallback::ToRead => AutomationMode::Read,
                };
                if next_mode != AutomationMode::Write {
                    lane.spec.mode = next_mode;
                    report.fallback_params.insert(*param_id);
                    pending_transitions.push(TransitionEvent {
                        tick: stop_tick,
                        param_id: *param_id,
                        from_mode: AutomationMode::Write,
                        to_mode: next_mode,
                        live_value: lane.live_value,
                        detail: format!("停止走带自动回退：覆写 -> {}", next_mode.label_zh()),
                    });
                }
            }
            lane.is_touched = false;
            lane.active_delta = 0.0;
            lane.state = LaneWriteState::Idle;
            lane.live_value = lane.evaluate_baseline(stop_tick);
        }
        self.transitions.extend(pending_transitions);
        if self.transport.preview_active && auto_discard_preview {
            let discarded = self.previews.len();
            self.previews.clear();
            self.transport.preview_active = false;
            self.transport.preview_start_tick = None;
            report.discarded_previews = discarded;
        }
        Ok(report)
    }

    fn ensure_playing_and_monotonic(&mut self, tick: u64) -> Result<(), AutomationError> {
        if !self.transport.is_playing {
            return Err(AutomationError::new(
                AutomationErrorCode::TransportNotPlaying,
                "走带未启动，无法执行实时自动化写入",
            ));
        }
        if tick < self.transport.current_tick {
            return Err(AutomationError::new(
                AutomationErrorCode::InvalidTickOrder,
                "写入时钟位置不能早于当前走带位置",
            ));
        }
        self.transport.current_tick = tick;
        Ok(())
    }

    fn get_lane(&self, param_id: u64) -> Result<&AutomationLane, AutomationError> {
        self.lanes.get(&param_id).ok_or_else(|| {
            AutomationError::new(
                AutomationErrorCode::ParamNotFound,
                format!("未找到已注册参数 {}", param_id),
            )
        })
    }

    fn get_lane_mut(&mut self, param_id: u64) -> Result<&mut AutomationLane, AutomationError> {
        self.lanes.get_mut(&param_id).ok_or_else(|| {
            AutomationError::new(
                AutomationErrorCode::ParamNotFound,
                format!("未找到已注册参数 {}", param_id),
            )
        })
    }
}

fn ensure_finite(value: f64, message: &str) -> Result<(), AutomationError> {
    if !value.is_finite() {
        return Err(AutomationError::new(
            AutomationErrorCode::NonFiniteValue,
            message,
        ));
    }
    Ok(())
}

fn interpolate(start: f64, end: f64, t: f64, shape: AutomationCurveShape) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    match shape {
        AutomationCurveShape::Hold => {
            if clamped_t >= 1.0 {
                end
            } else {
                start
            }
        }
        AutomationCurveShape::Linear => start + (end - start) * clamped_t,
        AutomationCurveShape::SmoothStep => {
            let s = clamped_t * clamped_t * (3.0 - 2.0 * clamped_t);
            start + (end - start) * s
        }
    }
}

#[cfg(test)]
mod tests;
