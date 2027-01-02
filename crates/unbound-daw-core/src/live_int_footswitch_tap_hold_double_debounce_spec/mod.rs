use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct FootswitchId(u32);

impl FootswitchId {
    pub fn new(raw: u32) -> Result<Self, FootswitchError> {
        if raw == 0 {
            return Err(FootswitchError::InvalidSwitchId);
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FootswitchPolarity {
    NormallyOpen,
    NormallyClosed,
}

impl FootswitchPolarity {
    pub fn decode_level(self, level: PhysicalLevel) -> LogicalEdge {
        match (self, level) {
            (Self::NormallyOpen, PhysicalLevel::Low) => LogicalEdge::Pressed,
            (Self::NormallyOpen, PhysicalLevel::High) => LogicalEdge::Released,
            (Self::NormallyClosed, PhysicalLevel::High) => LogicalEdge::Pressed,
            (Self::NormallyClosed, PhysicalLevel::Low) => LogicalEdge::Released,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PhysicalLevel {
    High,
    Low,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum LogicalEdge {
    Pressed,
    Released,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FootswitchMode {
    Momentary,
    TapOnly,
    TapOrHold,
    TapOrDouble,
    TapDoubleOrHold,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GestureKind {
    MomentaryPress,
    MomentaryRelease,
    SingleTap,
    DoubleTap,
    HoldStart,
    HoldRepeat,
    HoldEnd,
    BounceRejected,
}

impl GestureKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MomentaryPress => "瞬时按下",
            Self::MomentaryRelease => "瞬时释放",
            Self::SingleTap => "单击",
            Self::DoubleTap => "双击",
            Self::HoldStart => "长按开始",
            Self::HoldRepeat => "长按连发",
            Self::HoldEnd => "长按结束",
            Self::BounceRejected => "抖动已拦截",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::MomentaryPress => 1,
            Self::MomentaryRelease => 2,
            Self::SingleTap => 3,
            Self::DoubleTap => 4,
            Self::HoldStart => 5,
            Self::HoldRepeat => 6,
            Self::HoldEnd => 7,
            Self::BounceRejected => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DebouncePhase {
    Idle,
    DebouncePress,
    PressedPending,
    Holding,
    DebounceRelease,
    WaitDoubleTap,
    DebounceSecondPress,
    SecondPressedPending,
    DebounceSecondRelease,
}

impl DebouncePhase {
    pub fn is_debouncing(self) -> bool {
        matches!(
            self,
            Self::DebouncePress
                | Self::DebounceRelease
                | Self::DebounceSecondPress
                | Self::DebounceSecondRelease
        )
    }

    pub fn is_holding(self) -> bool {
        matches!(self, Self::Holding)
    }

    fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::DebouncePress => 1,
            Self::PressedPending => 2,
            Self::Holding => 3,
            Self::DebounceRelease => 4,
            Self::WaitDoubleTap => 5,
            Self::DebounceSecondPress => 6,
            Self::SecondPressedPending => 7,
            Self::DebounceSecondRelease => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StageAction {
    NextSong,
    PreviousSong,
    TogglePlay,
    ToggleClick,
    TapTempo,
    MuteAll,
    SceneJump(u32),
    LooperRecord,
    LooperUndo,
    Custom(u32),
}

impl StageAction {
    pub fn validate(self) -> Result<(), FootswitchError> {
        match self {
            Self::SceneJump(id) | Self::Custom(id) if id == 0 => {
                Err(FootswitchError::InvalidActionId)
            }
            _ => Ok(()),
        }
    }

    fn code(self) -> (u8, u32) {
        match self {
            Self::NextSong => (1, 0),
            Self::PreviousSong => (2, 0),
            Self::TogglePlay => (3, 0),
            Self::ToggleClick => (4, 0),
            Self::TapTempo => (5, 0),
            Self::MuteAll => (6, 0),
            Self::SceneJump(id) => (7, id),
            Self::LooperRecord => (8, 0),
            Self::LooperUndo => (9, 0),
            Self::Custom(id) => (10, id),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FootswitchError {
    InvalidSwitchId,
    InvalidTimingConfig(String),
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    SwitchNotRegistered {
        switch_id: u32,
    },
    DuplicateSwitchId {
        switch_id: u32,
    },
    ChannelLimitExceeded {
        limit: usize,
    },
    EmptyLabel,
    DuplicateBinding {
        switch_id: u32,
        gesture: GestureKind,
    },
    InvalidActionId,
}

impl FootswitchError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSwitchId => "脚踏开关编号必须大于零".to_owned(),
            Self::InvalidTimingConfig(detail) => format!("去抖与手势时间配置无效：{detail}"),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => format!(
                "时间戳必须单调递增：上一次为 {previous_us} 微秒，当前收到 {current_us} 微秒"
            ),
            Self::SwitchNotRegistered { switch_id } => {
                format!("脚踏开关编号 {switch_id} 尚未注册")
            }
            Self::DuplicateSwitchId { switch_id } => {
                format!("脚踏开关编号 {switch_id} 重复注册")
            }
            Self::ChannelLimitExceeded { limit } => {
                format!("脚踏开关通道数量超出上限 {limit}")
            }
            Self::EmptyLabel => "脚踏开关名称不能为空".to_owned(),
            Self::DuplicateBinding { switch_id, gesture } => {
                format!(
                    "脚踏开关 {switch_id} 的手势「{}」已存在动作绑定",
                    gesture.label_zh()
                )
            }
            Self::InvalidActionId => "动作参数编号必须大于零".to_owned(),
        }
    }
}

impl fmt::Display for FootswitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for FootswitchError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimingConfig {
    pub press_debounce_us: u64,
    pub release_debounce_us: u64,
    pub hold_threshold_us: u64,
    pub hold_repeat_interval_us: u64,
    pub double_tap_window_us: u64,
    pub chatter_lockout_us: u64,
    pub max_history_events: usize,
}

impl TimingConfig {
    pub fn validate(&self) -> Result<(), FootswitchError> {
        if self.press_debounce_us == 0 || self.press_debounce_us > 250_000 {
            return Err(FootswitchError::InvalidTimingConfig(
                "按下消抖窗口必须在 1 至 250000 微秒之间".to_owned(),
            ));
        }
        if self.release_debounce_us == 0 || self.release_debounce_us > 250_000 {
            return Err(FootswitchError::InvalidTimingConfig(
                "释放消抖窗口必须在 1 至 250000 微秒之间".to_owned(),
            ));
        }
        if self.hold_threshold_us <= self.press_debounce_us || self.hold_threshold_us > 10_000_000 {
            return Err(FootswitchError::InvalidTimingConfig(
                "长按阈值必须大于按下消抖窗口且不超过 10000000 微秒".to_owned(),
            ));
        }
        if self.hold_repeat_interval_us != 0
            && (self.hold_repeat_interval_us < 20_000 || self.hold_repeat_interval_us > 5_000_000)
        {
            return Err(FootswitchError::InvalidTimingConfig(
                "长按连发间隔必须为 0 或位于 20000 至 5000000 微秒之间".to_owned(),
            ));
        }
        if self.double_tap_window_us < self.release_debounce_us
            || self.double_tap_window_us > 2_000_000
        {
            return Err(FootswitchError::InvalidTimingConfig(
                "双击等待窗口必须不小于释放消抖窗口且不超过 2000000 微秒".to_owned(),
            ));
        }
        if self.chatter_lockout_us > 100_000 {
            return Err(FootswitchError::InvalidTimingConfig(
                "高频抖动锁止窗口不能超过 100000 微秒".to_owned(),
            ));
        }
        if self.max_history_events == 0 || self.max_history_events > 1024 {
            return Err(FootswitchError::InvalidTimingConfig(
                "历史事件缓存上限必须在 1 至 1024 之间".to_owned(),
            ));
        }
        Ok(())
    }
}

pub fn live_stage_default_timing() -> TimingConfig {
    TimingConfig {
        press_debounce_us: 15_000,
        release_debounce_us: 20_000,
        hold_threshold_us: 550_000,
        hold_repeat_interval_us: 0,
        double_tap_window_us: 280_000,
        chatter_lockout_us: 5_000,
        max_history_events: 128,
    }
}

pub fn fast_tap_tempo_timing() -> TimingConfig {
    TimingConfig {
        press_debounce_us: 8_000,
        release_debounce_us: 10_000,
        hold_threshold_us: 450_000,
        hold_repeat_interval_us: 0,
        double_tap_window_us: 200_000,
        chatter_lockout_us: 3_000,
        max_history_events: 128,
    }
}

pub fn heavy_stage_shoe_timing() -> TimingConfig {
    TimingConfig {
        press_debounce_us: 25_000,
        release_debounce_us: 30_000,
        hold_threshold_us: 700_000,
        hold_repeat_interval_us: 300_000,
        double_tap_window_us: 380_000,
        chatter_lockout_us: 10_000,
        max_history_events: 128,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GestureEvent {
    pub switch_id: FootswitchId,
    pub gesture: GestureKind,
    pub timestamp_us: u64,
    pub duration_us: u64,
    pub action: Option<StageAction>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SwitchStats {
    pub raw_edges: u64,
    pub accepted_presses: u64,
    pub accepted_releases: u64,
    pub bounce_rejected: u64,
    pub single_taps: u64,
    pub double_taps: u64,
    pub hold_starts: u64,
    pub hold_repeats: u64,
    pub hold_ends: u64,
}

impl SwitchStats {
    fn record_gesture(&mut self, gesture: GestureKind) {
        match gesture {
            GestureKind::MomentaryPress => {}
            GestureKind::MomentaryRelease => {}
            GestureKind::SingleTap => self.single_taps = self.single_taps.saturating_add(1),
            GestureKind::DoubleTap => self.double_taps = self.double_taps.saturating_add(1),
            GestureKind::HoldStart => self.hold_starts = self.hold_starts.saturating_add(1),
            GestureKind::HoldRepeat => self.hold_repeats = self.hold_repeats.saturating_add(1),
            GestureKind::HoldEnd => self.hold_ends = self.hold_ends.saturating_add(1),
            GestureKind::BounceRejected => {
                self.bounce_rejected = self.bounce_rejected.saturating_add(1);
            }
        }
    }

    pub fn merge_from(&mut self, other: &Self) {
        self.raw_edges = self.raw_edges.saturating_add(other.raw_edges);
        self.accepted_presses = self.accepted_presses.saturating_add(other.accepted_presses);
        self.accepted_releases = self
            .accepted_releases
            .saturating_add(other.accepted_releases);
        self.bounce_rejected = self.bounce_rejected.saturating_add(other.bounce_rejected);
        self.single_taps = self.single_taps.saturating_add(other.single_taps);
        self.double_taps = self.double_taps.saturating_add(other.double_tap_count());
        self.hold_starts = self.hold_starts.saturating_add(other.hold_starts);
        self.hold_repeats = self.hold_repeats.saturating_add(other.hold_repeats);
        self.hold_ends = self.hold_ends.saturating_add(other.hold_ends);
    }

    fn double_tap_count(&self) -> u64 {
        self.double_taps
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FootswitchChannel {
    id: FootswitchId,
    label: String,
    polarity: FootswitchPolarity,
    mode: FootswitchMode,
    timing: TimingConfig,
    bindings: BTreeMap<GestureKind, StageAction>,
    phase: DebouncePhase,
    last_timestamp_us: Option<u64>,
    last_raw_edge_us: Option<u64>,
    candidate_edge_us: Option<u64>,
    press_confirmed_us: Option<u64>,
    first_release_us: Option<u64>,
    second_press_confirmed_us: Option<u64>,
    last_hold_repeat_us: Option<u64>,
    was_holding: bool,
    stats: SwitchStats,
    history: Vec<GestureEvent>,
}

impl FootswitchChannel {
    pub fn new(
        id: FootswitchId,
        label: String,
        polarity: FootswitchPolarity,
        mode: FootswitchMode,
        timing: TimingConfig,
    ) -> Result<Self, FootswitchError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(FootswitchError::EmptyLabel);
        }
        timing.validate()?;
        Ok(Self {
            id,
            label: trimmed.to_owned(),
            polarity,
            mode,
            timing,
            bindings: BTreeMap::new(),
            phase: DebouncePhase::Idle,
            last_timestamp_us: None,
            last_raw_edge_us: None,
            candidate_edge_us: None,
            press_confirmed_us: None,
            first_release_us: None,
            second_press_confirmed_us: None,
            last_hold_repeat_us: None,
            was_holding: false,
            stats: SwitchStats::default(),
            history: Vec::new(),
        })
    }

    pub fn id(&self) -> FootswitchId {
        self.id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn polarity(&self) -> FootswitchPolarity {
        self.polarity
    }

    pub fn mode(&self) -> FootswitchMode {
        self.mode
    }

    pub fn timing(&self) -> TimingConfig {
        self.timing
    }

    pub fn phase(&self) -> DebouncePhase {
        self.phase
    }

    pub fn stats(&self) -> SwitchStats {
        self.stats
    }

    pub fn history(&self) -> &[GestureEvent] {
        &self.history
    }

    pub fn bindings(&self) -> &BTreeMap<GestureKind, StageAction> {
        &self.bindings
    }

    pub fn bind_action(
        &mut self,
        gesture: GestureKind,
        action: StageAction,
    ) -> Result<(), FootswitchError> {
        action.validate()?;
        if self.bindings.contains_key(&gesture) {
            return Err(FootswitchError::DuplicateBinding {
                switch_id: self.id.value(),
                gesture,
            });
        }
        self.bindings.insert(gesture, action);
        Ok(())
    }

    pub fn unbind_action(&mut self, gesture: GestureKind) -> Option<StageAction> {
        self.bindings.remove(&gesture)
    }

    pub fn reset(&mut self) {
        self.phase = DebouncePhase::Idle;
        self.last_timestamp_us = None;
        self.last_raw_edge_us = None;
        self.candidate_edge_us = None;
        self.press_confirmed_us = None;
        self.first_release_us = None;
        self.second_press_confirmed_us = None;
        self.last_hold_repeat_us = None;
        self.was_holding = false;
        self.stats = SwitchStats::default();
        self.history.clear();
    }

    fn ensure_monotonic(&mut self, timestamp_us: u64) -> Result<(), FootswitchError> {
        if let Some(prev) = self.last_timestamp_us
            && timestamp_us < prev
        {
            return Err(FootswitchError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: timestamp_us,
            });
        }
        self.last_timestamp_us = Some(timestamp_us);
        Ok(())
    }

    fn emit(&mut self, out: &mut Vec<GestureEvent>, gesture: GestureKind, ts: u64, dur: u64) {
        let action = if gesture == GestureKind::BounceRejected {
            None
        } else {
            self.bindings.get(&gesture).copied()
        };
        let event = GestureEvent {
            switch_id: self.id,
            gesture,
            timestamp_us: ts,
            duration_us: dur,
            action,
        };
        self.stats.record_gesture(gesture);
        if self.history.len() >= self.timing.max_history_events {
            self.history.remove(0);
        }
        self.history.push(event);
        out.push(event);
    }

    fn allows_hold(&self) -> bool {
        matches!(
            self.mode,
            FootswitchMode::TapOrHold | FootswitchMode::TapDoubleOrHold
        )
    }

    fn allows_double_tap(&self) -> bool {
        matches!(
            self.mode,
            FootswitchMode::TapOrDouble | FootswitchMode::TapDoubleOrHold
        )
    }

    pub fn ingest_level(
        &mut self,
        timestamp_us: u64,
        level: PhysicalLevel,
    ) -> Result<Vec<GestureEvent>, FootswitchError> {
        let edge = self.polarity.decode_level(level);
        self.ingest_edge(timestamp_us, edge)
    }

    pub fn ingest_edge(
        &mut self,
        timestamp_us: u64,
        edge: LogicalEdge,
    ) -> Result<Vec<GestureEvent>, FootswitchError> {
        self.ensure_monotonic(timestamp_us)?;
        let mut out = Vec::new();
        self.advance_timers(timestamp_us, &mut out);
        self.stats.raw_edges = self.stats.raw_edges.saturating_add(1);

        if self.timing.chatter_lockout_us > 0
            && let Some(last_raw) = self.last_raw_edge_us
            && timestamp_us.saturating_sub(last_raw) < self.timing.chatter_lockout_us
        {
            self.last_raw_edge_us = Some(timestamp_us);
            self.emit(&mut out, GestureKind::BounceRejected, timestamp_us, 0);
            return Ok(out);
        }
        self.last_raw_edge_us = Some(timestamp_us);

        match (self.phase, edge) {
            (DebouncePhase::Idle, LogicalEdge::Pressed) => {
                self.phase = DebouncePhase::DebouncePress;
                self.candidate_edge_us = Some(timestamp_us);
            }
            (DebouncePhase::Idle, LogicalEdge::Released) => {
                self.emit(&mut out, GestureKind::BounceRejected, timestamp_us, 0);
            }
            (DebouncePhase::DebouncePress, LogicalEdge::Released) => {
                let dur = self
                    .candidate_edge_us
                    .map_or(0, |start| timestamp_us.saturating_sub(start));
                self.phase = DebouncePhase::Idle;
                self.candidate_edge_us = None;
                self.emit(&mut out, GestureKind::BounceRejected, timestamp_us, dur);
            }
            (DebouncePhase::DebouncePress, LogicalEdge::Pressed) => {}
            (DebouncePhase::PressedPending, LogicalEdge::Released) => {
                self.phase = DebouncePhase::DebounceRelease;
                self.candidate_edge_us = Some(timestamp_us);
                self.was_holding = false;
            }
            (DebouncePhase::PressedPending, LogicalEdge::Pressed) => {}
            (DebouncePhase::Holding, LogicalEdge::Released) => {
                self.phase = DebouncePhase::DebounceRelease;
                self.candidate_edge_us = Some(timestamp_us);
                self.was_holding = true;
            }
            (DebouncePhase::Holding, LogicalEdge::Pressed) => {}
            (DebouncePhase::DebounceRelease, LogicalEdge::Pressed) => {
                let dur = self
                    .candidate_edge_us
                    .map_or(0, |start| timestamp_us.saturating_sub(start));
                self.candidate_edge_us = None;
                self.phase = if self.was_holding {
                    DebouncePhase::Holding
                } else {
                    DebouncePhase::PressedPending
                };
                self.emit(&mut out, GestureKind::BounceRejected, timestamp_us, dur);
            }
            (DebouncePhase::DebounceRelease, LogicalEdge::Released) => {}
            (DebouncePhase::WaitDoubleTap, LogicalEdge::Pressed) => {
                self.phase = DebouncePhase::DebounceSecondPress;
                self.candidate_edge_us = Some(timestamp_us);
            }
            (DebouncePhase::WaitDoubleTap, LogicalEdge::Released) => {
                self.emit(&mut out, GestureKind::BounceRejected, timestamp_us, 0);
            }
            (DebouncePhase::DebounceSecondPress, LogicalEdge::Released) => {
                let dur = self
                    .candidate_edge_us
                    .map_or(0, |start| timestamp_us.saturating_sub(start));
                self.candidate_edge_us = None;
                self.phase = DebouncePhase::WaitDoubleTap;
                self.emit(&mut out, GestureKind::BounceRejected, timestamp_us, dur);
            }
            (DebouncePhase::DebounceSecondPress, LogicalEdge::Pressed) => {}
            (DebouncePhase::SecondPressedPending, LogicalEdge::Released) => {
                self.phase = DebouncePhase::DebounceSecondRelease;
                self.candidate_edge_us = Some(timestamp_us);
            }
            (DebouncePhase::SecondPressedPending, LogicalEdge::Pressed) => {}
            (DebouncePhase::DebounceSecondRelease, LogicalEdge::Pressed) => {
                let dur = self
                    .candidate_edge_us
                    .map_or(0, |start| timestamp_us.saturating_sub(start));
                self.candidate_edge_us = None;
                self.phase = DebouncePhase::SecondPressedPending;
                self.emit(&mut out, GestureKind::BounceRejected, timestamp_us, dur);
            }
            (DebouncePhase::DebounceSecondRelease, LogicalEdge::Released) => {}
        }

        Ok(out)
    }

    pub fn tick(&mut self, timestamp_us: u64) -> Result<Vec<GestureEvent>, FootswitchError> {
        self.ensure_monotonic(timestamp_us)?;
        let mut out = Vec::new();
        self.advance_timers(timestamp_us, &mut out);
        Ok(out)
    }

    fn advance_timers(&mut self, now_us: u64, out: &mut Vec<GestureEvent>) {
        loop {
            match self.phase {
                DebouncePhase::DebouncePress => {
                    let Some(start) = self.candidate_edge_us else {
                        self.phase = DebouncePhase::Idle;
                        break;
                    };
                    if now_us.saturating_sub(start) >= self.timing.press_debounce_us {
                        self.stats.accepted_presses = self.stats.accepted_presses.saturating_add(1);
                        self.candidate_edge_us = None;
                        self.press_confirmed_us = Some(start);
                        self.was_holding = false;
                        self.last_hold_repeat_us = None;
                        self.phase = DebouncePhase::PressedPending;
                        if self.mode == FootswitchMode::Momentary {
                            let confirm_ts = start.saturating_add(self.timing.press_debounce_us);
                            self.emit(out, GestureKind::MomentaryPress, confirm_ts, 0);
                        }
                        continue;
                    }
                    break;
                }
                DebouncePhase::PressedPending => {
                    if self.allows_hold()
                        && let Some(press_start) = self.press_confirmed_us
                    {
                        let hold_at = press_start.saturating_add(self.timing.hold_threshold_us);
                        if now_us >= hold_at {
                            self.phase = DebouncePhase::Holding;
                            self.was_holding = true;
                            self.last_hold_repeat_us = Some(hold_at);
                            self.emit(
                                out,
                                GestureKind::HoldStart,
                                hold_at,
                                self.timing.hold_threshold_us,
                            );
                            continue;
                        }
                    }
                    break;
                }
                DebouncePhase::Holding => {
                    if self.timing.hold_repeat_interval_us > 0
                        && let Some(last_rep) = self.last_hold_repeat_us
                    {
                        let next_rep = last_rep.saturating_add(self.timing.hold_repeat_interval_us);
                        if now_us >= next_rep {
                            let dur = self
                                .press_confirmed_us
                                .map_or(0, |s| next_rep.saturating_sub(s));
                            self.last_hold_repeat_us = Some(next_rep);
                            self.emit(out, GestureKind::HoldRepeat, next_rep, dur);
                            continue;
                        }
                    }
                    break;
                }
                DebouncePhase::DebounceRelease => {
                    let Some(start) = self.candidate_edge_us else {
                        self.phase = DebouncePhase::Idle;
                        break;
                    };
                    if now_us.saturating_sub(start) >= self.timing.release_debounce_us {
                        self.stats.accepted_releases =
                            self.stats.accepted_releases.saturating_add(1);
                        let confirm_ts = start.saturating_add(self.timing.release_debounce_us);
                        let press_dur = self
                            .press_confirmed_us
                            .map_or(0, |s| start.saturating_sub(s));
                        self.candidate_edge_us = None;
                        self.last_hold_repeat_us = None;

                        if self.mode == FootswitchMode::Momentary {
                            self.phase = DebouncePhase::Idle;
                            self.press_confirmed_us = None;
                            self.emit(out, GestureKind::MomentaryRelease, confirm_ts, press_dur);
                        } else if self.was_holding {
                            self.phase = DebouncePhase::Idle;
                            self.press_confirmed_us = None;
                            self.was_holding = false;
                            self.emit(out, GestureKind::HoldEnd, confirm_ts, press_dur);
                        } else if self.allows_double_tap() {
                            self.phase = DebouncePhase::WaitDoubleTap;
                            self.first_release_us = Some(start);
                        } else {
                            self.phase = DebouncePhase::Idle;
                            self.press_confirmed_us = None;
                            self.emit(out, GestureKind::SingleTap, confirm_ts, press_dur);
                        }
                        continue;
                    }
                    break;
                }
                DebouncePhase::WaitDoubleTap => {
                    let Some(rel_start) = self.first_release_us else {
                        self.phase = DebouncePhase::Idle;
                        break;
                    };
                    let deadline = rel_start.saturating_add(self.timing.double_tap_window_us);
                    if now_us >= deadline {
                        let dur = self
                            .press_confirmed_us
                            .map_or(0, |s| rel_start.saturating_sub(s));
                        self.phase = DebouncePhase::Idle;
                        self.first_release_us = None;
                        self.press_confirmed_us = None;
                        self.emit(out, GestureKind::SingleTap, deadline, dur);
                        continue;
                    }
                    break;
                }
                DebouncePhase::DebounceSecondPress => {
                    let Some(start) = self.candidate_edge_us else {
                        self.phase = DebouncePhase::WaitDoubleTap;
                        break;
                    };
                    if now_us.saturating_sub(start) >= self.timing.press_debounce_us {
                        self.stats.accepted_presses = self.stats.accepted_presses.saturating_add(1);
                        self.candidate_edge_us = None;
                        self.second_press_confirmed_us = Some(start);
                        self.phase = DebouncePhase::SecondPressedPending;
                        continue;
                    }
                    break;
                }
                DebouncePhase::DebounceSecondRelease => {
                    let Some(start) = self.candidate_edge_us else {
                        self.phase = DebouncePhase::Idle;
                        break;
                    };
                    if now_us.saturating_sub(start) >= self.timing.release_debounce_us {
                        self.stats.accepted_releases =
                            self.stats.accepted_releases.saturating_add(1);
                        let confirm_ts = start.saturating_add(self.timing.release_debounce_us);
                        let total_dur = self
                            .press_confirmed_us
                            .map_or(0, |s| start.saturating_sub(s));
                        self.candidate_edge_us = None;
                        self.first_release_us = None;
                        self.press_confirmed_us = None;
                        self.second_press_confirmed_us = None;
                        self.phase = DebouncePhase::Idle;
                        self.emit(out, GestureKind::DoubleTap, confirm_ts, total_dur);
                        continue;
                    }
                    break;
                }
                DebouncePhase::Idle | DebouncePhase::SecondPressedPending => break,
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BankAuditReport {
    pub total_switches: usize,
    pub active_holding_count: usize,
    pub pending_debounce_count: usize,
    pub bound_gestures_total: usize,
    pub aggregate_stats: SwitchStats,
    pub fingerprint: u64,
    pub diagnostics_zh: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FootswitchBank {
    max_channels: usize,
    channels: BTreeMap<u32, FootswitchChannel>,
}

impl FootswitchBank {
    pub fn new(max_channels: usize) -> Result<Self, FootswitchError> {
        if max_channels == 0 || max_channels > 128 {
            return Err(FootswitchError::InvalidTimingConfig(
                "脚踏开关组通道上限必须在 1 至 128 之间".to_owned(),
            ));
        }
        Ok(Self {
            max_channels,
            channels: BTreeMap::new(),
        })
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn register_switch(
        &mut self,
        id: FootswitchId,
        label: String,
        polarity: FootswitchPolarity,
        mode: FootswitchMode,
        timing: TimingConfig,
    ) -> Result<(), FootswitchError> {
        if self.channels.contains_key(&id.value()) {
            return Err(FootswitchError::DuplicateSwitchId {
                switch_id: id.value(),
            });
        }
        if self.channels.len() >= self.max_channels {
            return Err(FootswitchError::ChannelLimitExceeded {
                limit: self.max_channels,
            });
        }
        let ch = FootswitchChannel::new(id, label, polarity, mode, timing)?;
        self.channels.insert(id.value(), ch);
        Ok(())
    }

    pub fn channel(&self, id: FootswitchId) -> Option<&FootswitchChannel> {
        self.channels.get(&id.value())
    }

    pub fn channel_mut(&mut self, id: FootswitchId) -> Option<&mut FootswitchChannel> {
        self.channels.get_mut(&id.value())
    }

    pub fn bind_action(
        &mut self,
        id: FootswitchId,
        gesture: GestureKind,
        action: StageAction,
    ) -> Result<(), FootswitchError> {
        let Some(ch) = self.channels.get_mut(&id.value()) else {
            return Err(FootswitchError::SwitchNotRegistered {
                switch_id: id.value(),
            });
        };
        ch.bind_action(gesture, action)
    }

    pub fn ingest_level(
        &mut self,
        id: FootswitchId,
        timestamp_us: u64,
        level: PhysicalLevel,
    ) -> Result<Vec<GestureEvent>, FootswitchError> {
        let Some(ch) = self.channels.get_mut(&id.value()) else {
            return Err(FootswitchError::SwitchNotRegistered {
                switch_id: id.value(),
            });
        };
        ch.ingest_level(timestamp_us, level)
    }

    pub fn ingest_edge(
        &mut self,
        id: FootswitchId,
        timestamp_us: u64,
        edge: LogicalEdge,
    ) -> Result<Vec<GestureEvent>, FootswitchError> {
        let Some(ch) = self.channels.get_mut(&id.value()) else {
            return Err(FootswitchError::SwitchNotRegistered {
                switch_id: id.value(),
            });
        };
        ch.ingest_edge(timestamp_us, edge)
    }

    pub fn tick_all(&mut self, timestamp_us: u64) -> Result<Vec<GestureEvent>, FootswitchError> {
        let mut combined = Vec::new();
        for ch in self.channels.values_mut() {
            let mut events = ch.tick(timestamp_us)?;
            combined.append(&mut events);
        }
        Ok(combined)
    }

    pub fn registered_ids(&self) -> BTreeSet<u32> {
        self.channels.keys().copied().collect()
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for (id, ch) in &self.channels {
            hash = fnv1a_u32(hash, *id);
            hash = fnv1a_bytes(hash, ch.label.as_bytes());
            hash = fnv1a_u8(hash, ch.phase.code());
            hash = fnv1a_u64(hash, ch.stats.single_taps);
            hash = fnv1a_u64(hash, ch.stats.double_taps);
            hash = fnv1a_u64(hash, ch.stats.hold_starts);
            hash = fnv1a_u64(hash, ch.stats.hold_repeats);
            hash = fnv1a_u64(hash, ch.stats.hold_ends);
            hash = fnv1a_u64(hash, ch.stats.bounce_rejected);
            for (gesture, action) in &ch.bindings {
                hash = fnv1a_u8(hash, gesture.code());
                let (ac, aid) = action.code();
                hash = fnv1a_u8(hash, ac);
                hash = fnv1a_u32(hash, aid);
            }
        }
        hash
    }

    pub fn audit_report(&self) -> BankAuditReport {
        let mut agg = SwitchStats::default();
        let mut active_holding = 0usize;
        let mut pending_debounce = 0usize;
        let mut bound_total = 0usize;
        let mut diagnostics = Vec::new();

        for ch in self.channels.values() {
            agg.merge_from(&ch.stats);
            bound_total = bound_total.saturating_add(ch.bindings.len());
            if ch.phase.is_holding() {
                active_holding = active_holding.saturating_add(1);
                diagnostics.push(format!(
                    "脚踏开关 {}「{}」当前处于长按保持状态",
                    ch.id.value(),
                    ch.label
                ));
            }
            if ch.phase.is_debouncing() {
                pending_debounce = pending_debounce.saturating_add(1);
                diagnostics.push(format!(
                    "脚踏开关 {}「{}」当前处于去抖确认窗口",
                    ch.id.value(),
                    ch.label
                ));
            }
            if ch.bindings.is_empty() {
                diagnostics.push(format!(
                    "脚踏开关 {}「{}」尚未配置任何手势动作绑定",
                    ch.id.value(),
                    ch.label
                ));
            }
        }

        BankAuditReport {
            total_switches: self.channels.len(),
            active_holding_count: active_holding,
            pending_debounce_count: pending_debounce,
            bound_gestures_total: bound_total,
            aggregate_stats: agg,
            fingerprint: self.deterministic_fingerprint(),
            diagnostics_zh: diagnostics,
        }
    }
}

fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(0x100000001b3)
}

fn fnv1a_u32(mut hash: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_u8(hash, b);
    }
    hash
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_u8(hash, b);
    }
    hash
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = fnv1a_u8(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
