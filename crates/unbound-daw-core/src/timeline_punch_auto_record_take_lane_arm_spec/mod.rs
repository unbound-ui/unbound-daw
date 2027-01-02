use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MIN_PUNCH_TICKS: u64 = 120;
const DEFAULT_MAX_ROLL_TICKS: u64 = 1_920_000;
const DEFAULT_MAX_TAKE_LANES: usize = 64;
const DEFAULT_MAX_MONITOR_LOGS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PunchPassId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputMonitorMode {
    Off,
    #[default]
    Auto,
    InputOnly,
    TapeStyle,
}

impl InputMonitorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭监听",
            Self::Auto => "自动监听",
            Self::InputOnly => "仅输入监听",
            Self::TapeStyle => "磁带式监听",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PunchState {
    #[default]
    Disarmed,
    ArmedIdle,
    PreRoll,
    Recording,
    PostRoll,
    Stopped,
}

impl PunchState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disarmed => "未武装",
            Self::ArmedIdle => "已武装待命",
            Self::PreRoll => "预卷中",
            Self::Recording => "穿插录音中",
            Self::PostRoll => "后卷中",
            Self::Stopped => "已停止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TakeLanePolicy {
    #[default]
    CreateNewLanePerPass,
    OverwriteExistingRange,
    AppendToActiveLane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorSwitchTrigger {
    ArmEnabled,
    ArmDisabled,
    PunchInEntered,
    PunchOutExited,
    TransportStarted,
    TransportStopped,
    ManualOverride,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoPunchError {
    InvalidPunchRange {
        punch_in: u64,
        punch_out: u64,
    },
    PunchRangeTooShort {
        duration_ticks: u64,
        min_duration_ticks: u64,
    },
    PunchOutExceedsTimeline {
        punch_out: u64,
        timeline_end: u64,
    },
    InvalidPreRoll {
        pre_roll_ticks: u64,
        max_pre_roll_ticks: u64,
    },
    InvalidPostRoll {
        post_roll_ticks: u64,
        max_post_roll_ticks: u64,
    },
    TrackProtected(TrackId),
    TrackNotFound(TrackId),
    TrackNotArmed(TrackId),
    TakeLaneLimitReached {
        track_id: TrackId,
        max_lanes: usize,
    },
    ActivePassExists(TrackId),
    NoActivePass(TrackId),
    InvalidStateTransition {
        from: PunchState,
        action: &'static str,
    },
    TickOverflow,
    TickUnderflow,
    ManualMonitorLocked(TrackId),
    EmptyTrackName,
    DuplicateTrack(TrackId),
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for AutoPunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPunchRange {
                punch_in,
                punch_out,
            } => write!(
                f,
                "穿入穿出点范围无效：穿入点 {punch_in} 必须小于穿出点 {punch_out}"
            ),
            Self::PunchRangeTooShort {
                duration_ticks,
                min_duration_ticks,
            } => write!(
                f,
                "穿插录音区间过短：当前 {duration_ticks} tick，最小要求 {min_duration_ticks} tick"
            ),
            Self::PunchOutExceedsTimeline {
                punch_out,
                timeline_end,
            } => write!(f, "穿出点 {punch_out} 超出时间线末尾 {timeline_end}"),
            Self::InvalidPreRoll {
                pre_roll_ticks,
                max_pre_roll_ticks,
            } => write!(f, "预卷时长 {pre_roll_ticks} 超出上限 {max_pre_roll_ticks}"),
            Self::InvalidPostRoll {
                post_roll_ticks,
                max_post_roll_ticks,
            } => write!(
                f,
                "后卷时长 {post_roll_ticks} 超出上限 {max_post_roll_ticks}"
            ),
            Self::TrackProtected(id) => {
                write!(f, "目标轨道 {} 已锁定或已冻结，禁止自动穿插录音", id.0)
            }
            Self::TrackNotFound(id) => write!(f, "找不到轨道 {}", id.0),
            Self::TrackNotArmed(id) => write!(f, "轨道 {} 尚未启用录音武装", id.0),
            Self::TakeLaneLimitReached {
                track_id,
                max_lanes,
            } => write!(f, "轨道 {} 的 Take 层数量已达上限 {max_lanes}", track_id.0),
            Self::ActivePassExists(id) => write!(f, "轨道 {} 已存在进行中的录音轮次", id.0),
            Self::NoActivePass(id) => write!(f, "轨道 {} 当前没有进行中的录音轮次", id.0),
            Self::InvalidStateTransition { from, action } => write!(
                f,
                "状态转换非法：当前处于「{}」，无法执行「{action}」",
                from.label_zh()
            ),
            Self::TickOverflow => write!(f, "时间轴刻度发生正向溢出"),
            Self::TickUnderflow => write!(f, "时间轴刻度发生负向溢出"),
            Self::ManualMonitorLocked(id) => {
                write!(f, "轨道 {} 的监听模式已手动锁定，无法自动切换", id.0)
            }
            Self::EmptyTrackName => write!(f, "轨道名称不能为空"),
            Self::DuplicateTrack(id) => write!(f, "轨道 {} 已存在，不能重复注册", id.0),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "修订号冲突：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for AutoPunchError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchWindowSpec {
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
    pub pre_roll_ticks: u64,
    pub post_roll_ticks: u64,
    pub min_punch_duration_ticks: u64,
    pub max_roll_ticks: u64,
    pub timeline_end_tick: u64,
}

impl PunchWindowSpec {
    pub fn new(punch_in_tick: u64, punch_out_tick: u64, timeline_end_tick: u64) -> Self {
        Self {
            punch_in_tick,
            punch_out_tick,
            pre_roll_ticks: 0,
            post_roll_ticks: 0,
            min_punch_duration_ticks: DEFAULT_MIN_PUNCH_TICKS,
            max_roll_ticks: DEFAULT_MAX_ROLL_TICKS,
            timeline_end_tick,
        }
    }

    pub fn validate(&self) -> Result<(), AutoPunchError> {
        if self.punch_in_tick >= self.punch_out_tick {
            return Err(AutoPunchError::InvalidPunchRange {
                punch_in: self.punch_in_tick,
                punch_out: self.punch_out_tick,
            });
        }
        let duration = self.punch_out_tick - self.punch_in_tick;
        if duration < self.min_punch_duration_ticks {
            return Err(AutoPunchError::PunchRangeTooShort {
                duration_ticks: duration,
                min_duration_ticks: self.min_punch_duration_ticks,
            });
        }
        if self.punch_out_tick > self.timeline_end_tick {
            return Err(AutoPunchError::PunchOutExceedsTimeline {
                punch_out: self.punch_out_tick,
                timeline_end: self.timeline_end_tick,
            });
        }
        if self.pre_roll_ticks > self.max_roll_ticks {
            return Err(AutoPunchError::InvalidPreRoll {
                pre_roll_ticks: self.pre_roll_ticks,
                max_pre_roll_ticks: self.max_roll_ticks,
            });
        }
        if self.post_roll_ticks > self.max_roll_ticks {
            return Err(AutoPunchError::InvalidPostRoll {
                post_roll_ticks: self.post_roll_ticks,
                max_post_roll_ticks: self.max_roll_ticks,
            });
        }
        Ok(())
    }

    pub fn duration_ticks(&self) -> u64 {
        self.punch_out_tick.saturating_sub(self.punch_in_tick)
    }

    pub fn pre_roll_start_tick(&self) -> Result<u64, AutoPunchError> {
        self.punch_in_tick
            .checked_sub(self.pre_roll_ticks)
            .ok_or(AutoPunchError::TickUnderflow)
    }

    pub fn post_roll_end_tick(&self) -> Result<u64, AutoPunchError> {
        let end = self
            .punch_out_tick
            .checked_add(self.post_roll_ticks)
            .ok_or(AutoPunchError::TickOverflow)?;
        Ok(end.min(self.timeline_end_tick))
    }

    pub fn contains_punch_tick(&self, tick: u64) -> bool {
        tick >= self.punch_in_tick && tick < self.punch_out_tick
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLaneRecord {
    pub lane_id: TakeLaneId,
    pub pass_id: Option<PunchPassId>,
    pub label: String,
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
    pub active: bool,
    pub audible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorTransitionLog {
    pub seq: u64,
    pub track_id: TrackId,
    pub trigger: MonitorSwitchTrigger,
    pub from_mode: InputMonitorMode,
    pub to_mode: InputMonitorMode,
    pub from_input_live: bool,
    pub to_input_live: bool,
    pub at_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPunchState {
    pub track_id: TrackId,
    pub name: String,
    pub armed: bool,
    pub locked: bool,
    pub frozen: bool,
    pub monitor_mode: InputMonitorMode,
    pub effective_input_live: bool,
    pub manual_monitor_lock: bool,
    pub take_policy: TakeLanePolicy,
    pub punch_state: PunchState,
    pub active_pass_id: Option<PunchPassId>,
    pub active_lane_id: Option<TakeLaneId>,
    pub take_lanes: BTreeMap<TakeLaneId, TakeLaneRecord>,
    pub max_take_lanes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoPunchEventSummary {
    pub track_id: TrackId,
    pub state: PunchState,
    pub created_lane_id: Option<TakeLaneId>,
    pub pass_id: Option<PunchPassId>,
    pub monitor_mode: InputMonitorMode,
    pub input_live: bool,
    pub revision: u64,
}

pub fn effective_input_monitor(
    mode: InputMonitorMode,
    armed: bool,
    state: PunchState,
    transport_running: bool,
) -> bool {
    match mode {
        InputMonitorMode::Off => false,
        InputMonitorMode::InputOnly => armed,
        InputMonitorMode::Auto => armed && (!transport_running || state == PunchState::Recording),
        InputMonitorMode::TapeStyle => {
            armed && (!transport_running || state == PunchState::Recording)
        }
    }
}

#[derive(Debug, Clone)]
pub struct AutoPunchCoordinator {
    window: PunchWindowSpec,
    tracks: BTreeMap<TrackId, TrackPunchState>,
    playhead_tick: u64,
    transport_running: bool,
    revision: u64,
    next_lane_id: u64,
    next_pass_id: u64,
    next_log_seq: u64,
    monitor_logs: Vec<MonitorTransitionLog>,
    max_logs: usize,
}

impl AutoPunchCoordinator {
    pub fn new(window: PunchWindowSpec) -> Result<Self, AutoPunchError> {
        window.validate()?;
        Ok(Self {
            window,
            tracks: BTreeMap::new(),
            playhead_tick: 0,
            transport_running: false,
            revision: 0,
            next_lane_id: 1,
            next_pass_id: 1,
            next_log_seq: 1,
            monitor_logs: Vec::new(),
            max_logs: DEFAULT_MAX_MONITOR_LOGS,
        })
    }

    pub fn window(&self) -> &PunchWindowSpec {
        &self.window
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn playhead_tick(&self) -> u64 {
        self.playhead_tick
    }

    pub fn is_transport_running(&self) -> bool {
        self.transport_running
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackPunchState> {
        self.tracks.get(&track_id)
    }

    pub fn monitor_logs(&self) -> &[MonitorTransitionLog] {
        &self.monitor_logs
    }

    pub fn armed_track_ids(&self) -> BTreeSet<TrackId> {
        self.tracks
            .iter()
            .filter_map(|(id, state)| if state.armed { Some(*id) } else { None })
            .collect()
    }

    pub fn register_track(
        &mut self,
        track_id: TrackId,
        name: String,
        take_policy: TakeLanePolicy,
        monitor_mode: InputMonitorMode,
    ) -> Result<(), AutoPunchError> {
        if name.trim().is_empty() {
            return Err(AutoPunchError::EmptyTrackName);
        }
        if self.tracks.contains_key(&track_id) {
            return Err(AutoPunchError::DuplicateTrack(track_id));
        }
        let state = TrackPunchState {
            track_id,
            name,
            armed: false,
            locked: false,
            frozen: false,
            monitor_mode,
            effective_input_live: false,
            manual_monitor_lock: false,
            take_policy,
            punch_state: PunchState::Disarmed,
            active_pass_id: None,
            active_lane_id: None,
            take_lanes: BTreeMap::new(),
            max_take_lanes: DEFAULT_MAX_TAKE_LANES,
        };
        self.tracks.insert(track_id, state);
        self.bump_revision();
        Ok(())
    }

    pub fn set_track_protection(
        &mut self,
        track_id: TrackId,
        locked: bool,
        frozen: bool,
    ) -> Result<(), AutoPunchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(AutoPunchError::TrackNotFound(track_id))?;
        track.locked = locked;
        track.frozen = frozen;
        if (locked || frozen) && track.armed {
            let from_mode = track.monitor_mode;
            let from_live = track.effective_input_live;
            track.armed = false;
            track.punch_state = PunchState::Disarmed;
            track.active_pass_id = None;
            track.effective_input_live = false;
            let to_mode = track.monitor_mode;
            self.push_monitor_log(
                track_id,
                MonitorSwitchTrigger::ArmDisabled,
                from_mode,
                to_mode,
                from_live,
                false,
                self.playhead_tick,
            );
        }
        self.bump_revision();
        Ok(())
    }

    pub fn set_track_take_policy(
        &mut self,
        track_id: TrackId,
        policy: TakeLanePolicy,
    ) -> Result<(), AutoPunchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(AutoPunchError::TrackNotFound(track_id))?;
        track.take_policy = policy;
        self.bump_revision();
        Ok(())
    }

    pub fn set_track_max_take_lanes(
        &mut self,
        track_id: TrackId,
        max_lanes: usize,
    ) -> Result<(), AutoPunchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(AutoPunchError::TrackNotFound(track_id))?;
        track.max_take_lanes = max_lanes;
        self.bump_revision();
        Ok(())
    }

    pub fn set_window(
        &mut self,
        window: PunchWindowSpec,
        expected_revision: u64,
    ) -> Result<u64, AutoPunchError> {
        if self.revision != expected_revision {
            return Err(AutoPunchError::RevisionConflict {
                expected: expected_revision,
                actual: self.revision,
            });
        }
        if self.transport_running {
            return Err(AutoPunchError::InvalidStateTransition {
                from: PunchState::Recording,
                action: "更新穿入穿出窗口",
            });
        }
        window.validate()?;
        self.window = window;
        self.bump_revision();
        Ok(self.revision)
    }

    pub fn set_track_arm(
        &mut self,
        track_id: TrackId,
        armed: bool,
    ) -> Result<AutoPunchEventSummary, AutoPunchError> {
        let transport_running = self.transport_running;
        let at_tick = self.playhead_tick;
        let (from_mode, from_live, to_mode, to_live, state, pass_id) = {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(AutoPunchError::TrackNotFound(track_id))?;
            if armed && (track.locked || track.frozen) {
                return Err(AutoPunchError::TrackProtected(track_id));
            }
            let from_mode = track.monitor_mode;
            let from_live = track.effective_input_live;
            track.armed = armed;
            track.punch_state = if armed {
                if transport_running {
                    PunchState::PreRoll
                } else {
                    PunchState::ArmedIdle
                }
            } else {
                track.active_pass_id = None;
                PunchState::Disarmed
            };
            let to_live = effective_input_monitor(
                track.monitor_mode,
                armed,
                track.punch_state,
                transport_running,
            );
            track.effective_input_live = to_live;
            (
                from_mode,
                from_live,
                track.monitor_mode,
                to_live,
                track.punch_state,
                track.active_pass_id,
            )
        };
        let trigger = if armed {
            MonitorSwitchTrigger::ArmEnabled
        } else {
            MonitorSwitchTrigger::ArmDisabled
        };
        if from_live != to_live || from_mode != to_mode {
            self.push_monitor_log(
                track_id, trigger, from_mode, to_mode, from_live, to_live, at_tick,
            );
        }
        self.bump_revision();
        Ok(AutoPunchEventSummary {
            track_id,
            state,
            created_lane_id: None,
            pass_id,
            monitor_mode: to_mode,
            input_live: to_live,
            revision: self.revision,
        })
    }

    pub fn set_monitor_mode(
        &mut self,
        track_id: TrackId,
        mode: InputMonitorMode,
        lock_manual: bool,
    ) -> Result<AutoPunchEventSummary, AutoPunchError> {
        let transport_running = self.transport_running;
        let at_tick = self.playhead_tick;
        let (from_mode, from_live, to_live, state, pass_id) = {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(AutoPunchError::TrackNotFound(track_id))?;
            let from_mode = track.monitor_mode;
            let from_live = track.effective_input_live;
            track.monitor_mode = mode;
            track.manual_monitor_lock = lock_manual;
            let to_live =
                effective_input_monitor(mode, track.armed, track.punch_state, transport_running);
            track.effective_input_live = to_live;
            (
                from_mode,
                from_live,
                to_live,
                track.punch_state,
                track.active_pass_id,
            )
        };
        self.push_monitor_log(
            track_id,
            MonitorSwitchTrigger::ManualOverride,
            from_mode,
            mode,
            from_live,
            to_live,
            at_tick,
        );
        self.bump_revision();
        Ok(AutoPunchEventSummary {
            track_id,
            state,
            created_lane_id: None,
            pass_id,
            monitor_mode: mode,
            input_live: to_live,
            revision: self.revision,
        })
    }

    pub fn clear_manual_monitor_lock(&mut self, track_id: TrackId) -> Result<(), AutoPunchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(AutoPunchError::TrackNotFound(track_id))?;
        track.manual_monitor_lock = false;
        self.bump_revision();
        Ok(())
    }

    pub fn apply_auto_monitor_switch(
        &mut self,
        track_id: TrackId,
        target_mode: InputMonitorMode,
    ) -> Result<AutoPunchEventSummary, AutoPunchError> {
        let transport_running = self.transport_running;
        let at_tick = self.playhead_tick;
        let (from_mode, from_live, to_live, state, pass_id) = {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(AutoPunchError::TrackNotFound(track_id))?;
            if track.manual_monitor_lock {
                return Err(AutoPunchError::ManualMonitorLocked(track_id));
            }
            let from_mode = track.monitor_mode;
            let from_live = track.effective_input_live;
            track.monitor_mode = target_mode;
            let to_live = effective_input_monitor(
                target_mode,
                track.armed,
                track.punch_state,
                transport_running,
            );
            track.effective_input_live = to_live;
            (
                from_mode,
                from_live,
                to_live,
                track.punch_state,
                track.active_pass_id,
            )
        };
        if from_mode != target_mode || from_live != to_live {
            self.push_monitor_log(
                track_id,
                MonitorSwitchTrigger::PunchInEntered,
                from_mode,
                target_mode,
                from_live,
                to_live,
                at_tick,
            );
        }
        self.bump_revision();
        Ok(AutoPunchEventSummary {
            track_id,
            state,
            created_lane_id: None,
            pass_id,
            monitor_mode: target_mode,
            input_live: to_live,
            revision: self.revision,
        })
    }

    pub fn start_transport(
        &mut self,
        start_tick: u64,
    ) -> Result<Vec<AutoPunchEventSummary>, AutoPunchError> {
        if start_tick > self.window.timeline_end_tick {
            return Err(AutoPunchError::PunchOutExceedsTimeline {
                punch_out: start_tick,
                timeline_end: self.window.timeline_end_tick,
            });
        }
        if self.transport_running {
            return Err(AutoPunchError::InvalidStateTransition {
                from: PunchState::Recording,
                action: "启动走带",
            });
        }
        self.transport_running = true;
        self.playhead_tick = start_tick;
        self.transition_armed_tracks(start_tick, MonitorSwitchTrigger::TransportStarted)
    }

    pub fn advance_playhead(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<AutoPunchEventSummary>, AutoPunchError> {
        if !self.transport_running {
            return Err(AutoPunchError::InvalidStateTransition {
                from: PunchState::Stopped,
                action: "推进播放头",
            });
        }
        if target_tick < self.playhead_tick {
            return Err(AutoPunchError::TickUnderflow);
        }
        if target_tick > self.window.timeline_end_tick {
            return Err(AutoPunchError::TickOverflow);
        }
        self.playhead_tick = target_tick;
        let trigger = if self.window.contains_punch_tick(target_tick) {
            MonitorSwitchTrigger::PunchInEntered
        } else {
            MonitorSwitchTrigger::PunchOutExited
        };
        self.transition_armed_tracks(target_tick, trigger)
    }

    pub fn stop_transport(&mut self) -> Result<Vec<AutoPunchEventSummary>, AutoPunchError> {
        if !self.transport_running {
            return Err(AutoPunchError::InvalidStateTransition {
                from: PunchState::Stopped,
                action: "停止走带",
            });
        }
        self.transport_running = false;
        let at_tick = self.playhead_tick;
        let track_ids: Vec<TrackId> = self.tracks.keys().copied().collect();
        let mut summaries = Vec::new();
        for track_id in track_ids {
            let log_item = {
                let Some(track) = self.tracks.get_mut(&track_id) else {
                    continue;
                };
                if !track.armed {
                    continue;
                }
                let from_mode = track.monitor_mode;
                let from_live = track.effective_input_live;
                track.punch_state = PunchState::Stopped;
                track.active_pass_id = None;
                let to_live = effective_input_monitor(
                    track.monitor_mode,
                    track.armed,
                    track.punch_state,
                    false,
                );
                track.effective_input_live = to_live;
                (
                    from_mode,
                    from_live,
                    track.monitor_mode,
                    to_live,
                    track.punch_state,
                )
            };
            let (from_mode, from_live, to_mode, to_live, state) = log_item;
            if from_live != to_live {
                self.push_monitor_log(
                    track_id,
                    MonitorSwitchTrigger::TransportStopped,
                    from_mode,
                    to_mode,
                    from_live,
                    to_live,
                    at_tick,
                );
            }
            self.bump_revision();
            summaries.push(AutoPunchEventSummary {
                track_id,
                state,
                created_lane_id: None,
                pass_id: None,
                monitor_mode: to_mode,
                input_live: to_live,
                revision: self.revision,
            });
        }
        Ok(summaries)
    }

    pub fn require_armed_for_pass(&self, track_id: TrackId) -> Result<(), AutoPunchError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(AutoPunchError::TrackNotFound(track_id))?;
        if track.locked || track.frozen {
            return Err(AutoPunchError::TrackProtected(track_id));
        }
        if !track.armed {
            return Err(AutoPunchError::TrackNotArmed(track_id));
        }
        if track.active_pass_id.is_some() {
            return Err(AutoPunchError::ActivePassExists(track_id));
        }
        Ok(())
    }

    pub fn finish_active_pass(&mut self, track_id: TrackId) -> Result<PunchPassId, AutoPunchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(AutoPunchError::TrackNotFound(track_id))?;
        let pass_id = track
            .active_pass_id
            .take()
            .ok_or(AutoPunchError::NoActivePass(track_id))?;
        track.punch_state = if self.transport_running {
            PunchState::PostRoll
        } else {
            PunchState::Stopped
        };
        track.effective_input_live = effective_input_monitor(
            track.monitor_mode,
            track.armed,
            track.punch_state,
            self.transport_running,
        );
        self.bump_revision();
        Ok(pass_id)
    }

    fn transition_armed_tracks(
        &mut self,
        at_tick: u64,
        base_trigger: MonitorSwitchTrigger,
    ) -> Result<Vec<AutoPunchEventSummary>, AutoPunchError> {
        let track_ids: Vec<TrackId> = self
            .tracks
            .iter()
            .filter_map(|(id, state)| if state.armed { Some(*id) } else { None })
            .collect();
        let target_state = if at_tick < self.window.punch_in_tick {
            PunchState::PreRoll
        } else if self.window.contains_punch_tick(at_tick) {
            PunchState::Recording
        } else {
            PunchState::PostRoll
        };
        let punch_in = self.window.punch_in_tick;
        let punch_out = self.window.punch_out_tick;
        let mut summaries = Vec::new();
        for track_id in track_ids {
            let mut created_lane_id = None;
            let (prev_state, from_mode, from_live, to_mode, to_live, pass_id) = {
                let track = self
                    .tracks
                    .get_mut(&track_id)
                    .ok_or(AutoPunchError::TrackNotFound(track_id))?;
                let prev_state = track.punch_state;
                let from_mode = track.monitor_mode;
                let from_live = track.effective_input_live;
                if target_state == PunchState::Recording && prev_state != PunchState::Recording {
                    let pass = PunchPassId(self.next_pass_id);
                    self.next_pass_id = self.next_pass_id.saturating_add(1);
                    let lane_id = match track.take_policy {
                        TakeLanePolicy::CreateNewLanePerPass => {
                            if track.take_lanes.len() >= track.max_take_lanes {
                                return Err(AutoPunchError::TakeLaneLimitReached {
                                    track_id,
                                    max_lanes: track.max_take_lanes,
                                });
                            }
                            let new_id = TakeLaneId(self.next_lane_id);
                            self.next_lane_id = self.next_lane_id.saturating_add(1);
                            for existing in track.take_lanes.values_mut() {
                                existing.active = false;
                            }
                            let index = track.take_lanes.len() + 1;
                            let record = TakeLaneRecord {
                                lane_id: new_id,
                                pass_id: Some(pass),
                                label: format!("Take {index}"),
                                punch_in_tick: punch_in,
                                punch_out_tick: punch_out,
                                active: true,
                                audible: true,
                            };
                            track.take_lanes.insert(new_id, record);
                            track.active_lane_id = Some(new_id);
                            created_lane_id = Some(new_id);
                            new_id
                        }
                        TakeLanePolicy::OverwriteExistingRange => {
                            if let Some(existing_id) = track.active_lane_id {
                                if let Some(record) = track.take_lanes.get_mut(&existing_id) {
                                    record.pass_id = Some(pass);
                                    record.punch_in_tick = punch_in;
                                    record.punch_out_tick = punch_out;
                                    record.active = true;
                                }
                                existing_id
                            } else {
                                if track.take_lanes.len() >= track.max_take_lanes {
                                    return Err(AutoPunchError::TakeLaneLimitReached {
                                        track_id,
                                        max_lanes: track.max_take_lanes,
                                    });
                                }
                                let new_id = TakeLaneId(self.next_lane_id);
                                self.next_lane_id = self.next_lane_id.saturating_add(1);
                                let record = TakeLaneRecord {
                                    lane_id: new_id,
                                    pass_id: Some(pass),
                                    label: String::from("Take 1"),
                                    punch_in_tick: punch_in,
                                    punch_out_tick: punch_out,
                                    active: true,
                                    audible: true,
                                };
                                track.take_lanes.insert(new_id, record);
                                track.active_lane_id = Some(new_id);
                                created_lane_id = Some(new_id);
                                new_id
                            }
                        }
                        TakeLanePolicy::AppendToActiveLane => {
                            if let Some(existing_id) = track.active_lane_id {
                                if let Some(record) = track.take_lanes.get_mut(&existing_id) {
                                    record.pass_id = Some(pass);
                                    record.punch_out_tick = record.punch_out_tick.max(punch_out);
                                    record.active = true;
                                }
                                existing_id
                            } else {
                                if track.take_lanes.len() >= track.max_take_lanes {
                                    return Err(AutoPunchError::TakeLaneLimitReached {
                                        track_id,
                                        max_lanes: track.max_take_lanes,
                                    });
                                }
                                let new_id = TakeLaneId(self.next_lane_id);
                                self.next_lane_id = self.next_lane_id.saturating_add(1);
                                let record = TakeLaneRecord {
                                    lane_id: new_id,
                                    pass_id: Some(pass),
                                    label: String::from("Take 1"),
                                    punch_in_tick: punch_in,
                                    punch_out_tick: punch_out,
                                    active: true,
                                    audible: true,
                                };
                                track.take_lanes.insert(new_id, record);
                                track.active_lane_id = Some(new_id);
                                created_lane_id = Some(new_id);
                                new_id
                            }
                        }
                    };
                    track.active_lane_id = Some(lane_id);
                    track.active_pass_id = Some(pass);
                } else if target_state != PunchState::Recording
                    && prev_state == PunchState::Recording
                {
                    track.active_pass_id = None;
                }
                track.punch_state = target_state;
                let to_live =
                    effective_input_monitor(track.monitor_mode, track.armed, target_state, true);
                track.effective_input_live = to_live;
                (
                    prev_state,
                    from_mode,
                    from_live,
                    track.monitor_mode,
                    to_live,
                    track.active_pass_id,
                )
            };
            let trigger = if target_state == PunchState::Recording
                && prev_state != PunchState::Recording
            {
                MonitorSwitchTrigger::PunchInEntered
            } else if prev_state == PunchState::Recording && target_state != PunchState::Recording {
                MonitorSwitchTrigger::PunchOutExited
            } else {
                base_trigger
            };
            if from_live != to_live {
                self.push_monitor_log(
                    track_id, trigger, from_mode, to_mode, from_live, to_live, at_tick,
                );
            }
            self.bump_revision();
            summaries.push(AutoPunchEventSummary {
                track_id,
                state: target_state,
                created_lane_id,
                pass_id,
                monitor_mode: to_mode,
                input_live: to_live,
                revision: self.revision,
            });
        }
        Ok(summaries)
    }

    #[allow(clippy::too_many_arguments)]
    fn push_monitor_log(
        &mut self,
        track_id: TrackId,
        trigger: MonitorSwitchTrigger,
        from_mode: InputMonitorMode,
        to_mode: InputMonitorMode,
        from_input_live: bool,
        to_input_live: bool,
        at_tick: u64,
    ) {
        if self.monitor_logs.len() >= self.max_logs {
            self.monitor_logs.remove(0);
        }
        let seq = self.next_log_seq;
        self.next_log_seq = self.next_log_seq.saturating_add(1);
        self.monitor_logs.push(MonitorTransitionLog {
            seq,
            track_id,
            trigger,
            from_mode,
            to_mode,
            from_input_live,
            to_input_live,
            at_tick,
        });
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
