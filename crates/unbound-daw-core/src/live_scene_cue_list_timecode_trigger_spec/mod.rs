use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
}

impl FrameRate {
    pub fn frames_per_second(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30 => 30,
        }
    }

    pub fn frame_duration_us(self) -> u64 {
        match self {
            Self::Fps24 => 41_667,
            Self::Fps25 => 40_000,
            Self::Fps2997Drop => 33_367,
            Self::Fps30 => 33_333,
        }
    }
}

impl fmt::Display for FrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fps24 => write!(f, "24帧每秒"),
            Self::Fps25 => write!(f, "25帧每秒"),
            Self::Fps2997Drop => write!(f, "29.97丢帧每秒"),
            Self::Fps30 => write!(f, "30帧每秒"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueNumber {
    major: u32,
    minor_thousandths: u16,
}

impl CueNumber {
    pub fn new(major: u32, minor_thousandths: u16) -> Result<Self, CueListError> {
        if minor_thousandths > 999 {
            return Err(CueListError::InvalidCueNumber(format!(
                "编号小数千分位 {minor_thousandths} 超出允许上限 999"
            )));
        }
        if major == 0 && minor_thousandths == 0 {
            return Err(CueListError::InvalidCueNumber(
                "场景队列编号必须大于零".to_string(),
            ));
        }
        Ok(Self {
            major,
            minor_thousandths,
        })
    }

    pub fn parse(raw: &str) -> Result<Self, CueListError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CueListError::InvalidCueNumber(
                "场景队列编号不能为空字符串".to_string(),
            ));
        }
        let mut parts = trimmed.split('.');
        let major_str = parts.next().ok_or_else(|| {
            CueListError::InvalidCueNumber("场景队列编号缺少主编号部分".to_string())
        })?;
        let minor_opt = parts.next();
        if parts.next().is_some() {
            return Err(CueListError::InvalidCueNumber(format!(
                "场景队列编号「{trimmed}」包含多个小数点"
            )));
        }
        if major_str.is_empty() || !major_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CueListError::InvalidCueNumber(format!(
                "场景队列编号「{trimmed}」主编号包含非法字符"
            )));
        }
        let major = major_str.parse::<u32>().map_err(|_| {
            CueListError::InvalidCueNumber(format!("场景队列编号「{trimmed}」主编号数值溢出"))
        })?;
        let minor_thousandths = match minor_opt {
            None => 0,
            Some(minor_str) => {
                if minor_str.is_empty()
                    || minor_str.len() > 3
                    || !minor_str.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(CueListError::InvalidCueNumber(format!(
                        "场景队列编号「{trimmed}」小数部分必须为 1 至 3 位数字"
                    )));
                }
                let parsed = minor_str.parse::<u16>().map_err(|_| {
                    CueListError::InvalidCueNumber(format!(
                        "场景队列编号「{trimmed}」小数部分解析失败"
                    ))
                })?;
                match minor_str.len() {
                    1 => parsed * 100,
                    2 => parsed * 10,
                    _ => parsed,
                }
            }
        };
        Self::new(major, minor_thousandths)
    }

    pub fn major(self) -> u32 {
        self.major
    }

    pub fn minor_thousandths(self) -> u16 {
        self.minor_thousandths
    }
}

impl fmt::Display for CueNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.minor_thousandths == 0 {
            write!(f, "{}", self.major)
        } else if self.minor_thousandths.is_multiple_of(100) {
            write!(f, "{}.{}", self.major, self.minor_thousandths / 100)
        } else if self.minor_thousandths.is_multiple_of(10) {
            write!(f, "{}.{:02}", self.major, self.minor_thousandths / 10)
        } else {
            write!(f, "{}.{:03}", self.major, self.minor_thousandths)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timecode {
    hours: u8,
    minutes: u8,
    seconds: u8,
    frames: u8,
    rate: FrameRate,
}

impl Timecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: FrameRate,
    ) -> Result<Self, CueListError> {
        if hours >= 24 {
            return Err(CueListError::InvalidTimecode(format!(
                "小时数 {hours} 超出 0 至 23 有效范围"
            )));
        }
        if minutes >= 60 {
            return Err(CueListError::InvalidTimecode(format!(
                "分钟数 {minutes} 超出 0 至 59 有效范围"
            )));
        }
        if seconds >= 60 {
            return Err(CueListError::InvalidTimecode(format!(
                "秒数 {seconds} 超出 0 至 59 有效范围"
            )));
        }
        let max_frames = rate.frames_per_second();
        if u32::from(frames) >= max_frames {
            return Err(CueListError::InvalidTimecode(format!(
                "帧数 {frames} 超出帧率 {rate} 允许上限"
            )));
        }
        if matches!(rate, FrameRate::Fps2997Drop)
            && seconds == 0
            && !minutes.is_multiple_of(10)
            && frames < 2
        {
            return Err(CueListError::InvalidTimecode(format!(
                "丢帧时间码 {:02}:{:02}:{:02};{:02} 属于非十分钟整点被跳过帧",
                hours, minutes, seconds, frames
            )));
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        })
    }

    pub fn hours(self) -> u8 {
        self.hours
    }

    pub fn minutes(self) -> u8 {
        self.minutes
    }

    pub fn seconds(self) -> u8 {
        self.seconds
    }

    pub fn frames(self) -> u8 {
        self.frames
    }

    pub fn rate(self) -> FrameRate {
        self.rate
    }

    pub fn to_total_frames(self) -> u64 {
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let fps = u64::from(self.rate.frames_per_second());
        let raw_frames =
            ((total_minutes * 60) + u64::from(self.seconds)) * fps + u64::from(self.frames);
        match self.rate {
            FrameRate::Fps2997Drop => {
                let dropped = 2 * (total_minutes - (total_minutes / 10));
                raw_frames.saturating_sub(dropped)
            }
            FrameRate::Fps24 | FrameRate::Fps25 | FrameRate::Fps30 => raw_frames,
        }
    }

    pub fn to_micros(self) -> u64 {
        self.to_total_frames()
            .saturating_mul(self.rate.frame_duration_us())
    }
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = match self.rate {
            FrameRate::Fps2997Drop => ';',
            FrameRate::Fps24 | FrameRate::Fps25 | FrameRate::Fps30 => ':',
        };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTriggerMode {
    ManualGo,
    AutoFollow { delay_ms: u64 },
    AutoContinue { delay_ms: u64 },
    TimecodeTrigger { target: Timecode },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueEntry {
    pub number: CueNumber,
    pub label: String,
    pub scene_id: String,
    pub trigger_mode: CueTriggerMode,
    pub fade_in_ms: u64,
    pub hold_ms: u64,
    pub parameter_overrides: BTreeMap<String, i32>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerPolicy {
    pub frame_rate: FrameRate,
    pub go_debounce_ms: u64,
    pub chase_jump_threshold_frames: u64,
    pub panic_fade_out_ms: u64,
}

impl TriggerPolicy {
    pub fn validate(self) -> Result<(), CueListError> {
        if self.chase_jump_threshold_frames == 0 {
            return Err(CueListError::InvalidPolicy(
                "时间码跳帧追赶阈值必须大于零".to_string(),
            ));
        }
        if self.panic_fade_out_ms == 0 {
            return Err(CueListError::InvalidPolicy(
                "急停淡出时长必须大于零毫秒".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackPhase {
    Idle,
    Standby {
        armed_cue: CueNumber,
    },
    Running {
        active_cue: CueNumber,
        next_cue: Option<CueNumber>,
        cue_started_at_ms: u64,
        fade_complete_at_ms: u64,
    },
    PanicFading {
        started_at_ms: u64,
        fade_duration_ms: u64,
        remaining_ms: u64,
        interrupted_cue: Option<CueNumber>,
    },
    PanicHalted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerReason {
    ManualGo,
    AutoFollow,
    AutoContinue,
    TimecodeCrossed(Timecode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueExecutionEvent {
    StandbyArmed {
        cue: CueNumber,
        diagnostic: String,
    },
    CueTriggered {
        cue: CueNumber,
        scene_id: String,
        reason: TriggerReason,
        timestamp_ms: u64,
        diagnostic: String,
    },
    GoDebounced {
        requested_at_ms: u64,
        remaining_window_ms: u64,
        diagnostic: String,
    },
    ChaseJumpSilentCatchup {
        from_frame: u64,
        to_frame: u64,
        settled_cue: Option<CueNumber>,
        skipped_cues: Vec<CueNumber>,
        active_parameters: BTreeMap<String, i32>,
        diagnostic: String,
    },
    PanicFadeStarted {
        interrupted_cue: Option<CueNumber>,
        fade_duration_ms: u64,
        diagnostic: String,
    },
    PanicFadeCompleted {
        timestamp_ms: u64,
        diagnostic: String,
    },
    PanicRecovered {
        armed_cue: Option<CueNumber>,
        diagnostic: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueListError {
    InvalidCueNumber(String),
    DuplicateCueNumber(CueNumber),
    EmptyField(&'static str),
    InvalidTimecode(String),
    FrameRateMismatch {
        expected: FrameRate,
        actual: FrameRate,
    },
    InvalidPolicy(String),
    CueNotFound(CueNumber),
    CueDisabled(CueNumber),
    NoEnabledCue,
    NotInStandby,
    NoNextCue,
    BlockedByPanic,
    AlreadyInPanic,
    PanicFadeStillRunning,
    NotInPanic,
}

impl fmt::Display for CueListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCueNumber(reason) => write!(f, "非法场景队列编号：{reason}"),
            Self::DuplicateCueNumber(num) => write!(f, "场景队列编号 {num} 已存在"),
            Self::EmptyField(field) => write!(f, "必填字段「{field}」不能为空"),
            Self::InvalidTimecode(reason) => write!(f, "非法时间码：{reason}"),
            Self::FrameRateMismatch { expected, actual } => {
                write!(f, "时间码帧率不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidPolicy(reason) => write!(f, "触发策略配置无效：{reason}"),
            Self::CueNotFound(num) => write!(f, "未找到场景队列编号 {num}"),
            Self::CueDisabled(num) => write!(f, "场景队列编号 {num} 当前处于禁用状态"),
            Self::NoEnabledCue => write!(f, "当前队列中没有可预备的启用条目"),
            Self::NotInStandby => write!(f, "当前未处于预备或运行状态，无法执行手动推进"),
            Self::NoNextCue => write!(f, "已到达队列末尾，没有下一条可触发场景"),
            Self::BlockedByPanic => write!(f, "当前处于急停淡出或急停锁定状态，已拦截常规触发"),
            Self::AlreadyInPanic => write!(f, "系统已处于急停淡出或急停锁定状态"),
            Self::PanicFadeStillRunning => write!(f, "急停淡出尚未完成，暂不允许解除急停"),
            Self::NotInPanic => write!(f, "当前未处于急停锁定状态，无需执行解除操作"),
        }
    }
}

impl Error for CueListError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingAutoTrigger {
    cue: CueNumber,
    reason: TriggerReason,
    scheduled_at_ms: u64,
}

#[derive(Debug, Clone)]
pub struct CueListEngine {
    policy: TriggerPolicy,
    cues: BTreeMap<CueNumber, CueEntry>,
    phase: PlaybackPhase,
    last_go_accepted_ms: Option<u64>,
    last_timecode_frame: Option<u64>,
    triggered_timecode_cues: BTreeSet<CueNumber>,
    pending_auto_triggers: Vec<PendingAutoTrigger>,
    active_scene_id: Option<String>,
    active_parameters: BTreeMap<String, i32>,
}

impl CueListEngine {
    pub fn new(policy: TriggerPolicy) -> Result<Self, CueListError> {
        policy.validate()?;
        Ok(Self {
            policy,
            cues: BTreeMap::new(),
            phase: PlaybackPhase::Idle,
            last_go_accepted_ms: None,
            last_timecode_frame: None,
            triggered_timecode_cues: BTreeSet::new(),
            pending_auto_triggers: Vec::new(),
            active_scene_id: None,
            active_parameters: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> TriggerPolicy {
        self.policy
    }

    pub fn phase(&self) -> PlaybackPhase {
        self.phase
    }

    pub fn active_scene_id(&self) -> Option<&str> {
        self.active_scene_id.as_deref()
    }

    pub fn active_parameters(&self) -> &BTreeMap<String, i32> {
        &self.active_parameters
    }

    pub fn last_timecode_frame(&self) -> Option<u64> {
        self.last_timecode_frame
    }

    pub fn cue_numbers(&self) -> Vec<CueNumber> {
        self.cues.keys().copied().collect()
    }

    pub fn insert_cue(&mut self, entry: CueEntry) -> Result<(), CueListError> {
        if entry.label.trim().is_empty() {
            return Err(CueListError::EmptyField("条目名称"));
        }
        if entry.scene_id.trim().is_empty() {
            return Err(CueListError::EmptyField("场景标识"));
        }
        if let CueTriggerMode::TimecodeTrigger { target } = entry.trigger_mode
            && target.rate() != self.policy.frame_rate
        {
            return Err(CueListError::FrameRateMismatch {
                expected: self.policy.frame_rate,
                actual: target.rate(),
            });
        }
        if self.cues.contains_key(&entry.number) {
            return Err(CueListError::DuplicateCueNumber(entry.number));
        }
        self.cues.insert(entry.number, entry);
        Ok(())
    }

    pub fn arm_standby(
        &mut self,
        target: Option<CueNumber>,
    ) -> Result<CueExecutionEvent, CueListError> {
        if matches!(
            self.phase,
            PlaybackPhase::PanicFading { .. } | PlaybackPhase::PanicHalted
        ) {
            return Err(CueListError::BlockedByPanic);
        }
        let cue = match target {
            Some(num) => {
                let entry = self.cues.get(&num).ok_or(CueListError::CueNotFound(num))?;
                if !entry.enabled {
                    return Err(CueListError::CueDisabled(num));
                }
                num
            }
            None => self.first_enabled_cue().ok_or(CueListError::NoEnabledCue)?,
        };
        self.pending_auto_triggers.clear();
        self.phase = PlaybackPhase::Standby { armed_cue: cue };
        Ok(CueExecutionEvent::StandbyArmed {
            cue,
            diagnostic: format!("已进入预备状态，待触发场景编号 {cue}"),
        })
    }

    pub fn trigger_manual_go(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<CueExecutionEvent>, CueListError> {
        let target_cue = match self.phase {
            PlaybackPhase::PanicFading { .. } | PlaybackPhase::PanicHalted => {
                return Err(CueListError::BlockedByPanic);
            }
            PlaybackPhase::Idle => return Err(CueListError::NotInStandby),
            PlaybackPhase::Standby { armed_cue } => armed_cue,
            PlaybackPhase::Running { next_cue, .. } => next_cue.ok_or(CueListError::NoNextCue)?,
        };

        if let Some(prev_ms) = self.last_go_accepted_ms {
            let elapsed = now_ms.saturating_sub(prev_ms);
            if elapsed < self.policy.go_debounce_ms {
                let remaining_window_ms = self.policy.go_debounce_ms - elapsed;
                return Ok(vec![CueExecutionEvent::GoDebounced {
                    requested_at_ms: now_ms,
                    remaining_window_ms,
                    diagnostic: format!(
                        "防误触保护生效，距上次手动推进仅 {elapsed} 毫秒，剩余保护窗口 {remaining_window_ms} 毫秒"
                    ),
                }]);
            }
        }

        self.last_go_accepted_ms = Some(now_ms);
        self.pending_auto_triggers.clear();
        let mut events = Vec::new();
        if let Some(ev) = self.fire_cue(target_cue, TriggerReason::ManualGo, now_ms) {
            events.push(ev);
        }
        Ok(events)
    }

    pub fn advance_clock(&mut self, now_ms: u64) -> Vec<CueExecutionEvent> {
        let mut events = Vec::new();
        if let PlaybackPhase::PanicFading {
            started_at_ms,
            fade_duration_ms,
            interrupted_cue,
            ..
        } = self.phase
        {
            let elapsed = now_ms.saturating_sub(started_at_ms);
            if elapsed >= fade_duration_ms {
                self.phase = PlaybackPhase::PanicHalted;
                self.active_scene_id = None;
                self.active_parameters.clear();
                self.pending_auto_triggers.clear();
                events.push(CueExecutionEvent::PanicFadeCompleted {
                    timestamp_ms: now_ms,
                    diagnostic: format!("急停淡出在 {now_ms} 毫秒完成，所有演出输出已静默锁定"),
                });
            } else {
                self.phase = PlaybackPhase::PanicFading {
                    started_at_ms,
                    fade_duration_ms,
                    remaining_ms: fade_duration_ms - elapsed,
                    interrupted_cue,
                };
            }
            return events;
        }

        if matches!(self.phase, PlaybackPhase::PanicHalted) {
            return events;
        }

        loop {
            let next_idx = self
                .pending_auto_triggers
                .iter()
                .enumerate()
                .filter(|(_, item)| item.scheduled_at_ms <= now_ms)
                .min_by_key(|(_, item)| (item.scheduled_at_ms, item.cue))
                .map(|(idx, _)| idx);

            let Some(idx) = next_idx else {
                break;
            };
            let item = self.pending_auto_triggers.remove(idx);
            if let Some(ev) = self.fire_cue(item.cue, item.reason, item.scheduled_at_ms) {
                events.push(ev);
            }
        }
        events
    }

    pub fn ingest_timecode(
        &mut self,
        tc: Timecode,
        now_ms: u64,
    ) -> Result<Vec<CueExecutionEvent>, CueListError> {
        if tc.rate() != self.policy.frame_rate {
            return Err(CueListError::FrameRateMismatch {
                expected: self.policy.frame_rate,
                actual: tc.rate(),
            });
        }
        if matches!(
            self.phase,
            PlaybackPhase::PanicFading { .. } | PlaybackPhase::PanicHalted
        ) {
            return Err(CueListError::BlockedByPanic);
        }

        let curr_frame = tc.to_total_frames();
        let Some(prev_frame) = self.last_timecode_frame else {
            self.last_timecode_frame = Some(curr_frame);
            if curr_frame > self.policy.chase_jump_threshold_frames {
                return Ok(vec![self.perform_chase_jump(0, curr_frame, now_ms)]);
            }
            let exact_matches = self.collect_exact_timecode_cues(curr_frame);
            let mut events = Vec::new();
            for (cue_num, target_tc) in exact_matches {
                if self.triggered_timecode_cues.insert(cue_num)
                    && let Some(ev) =
                        self.fire_cue(cue_num, TriggerReason::TimecodeCrossed(target_tc), now_ms)
                {
                    events.push(ev);
                }
            }
            return Ok(events);
        };

        if curr_frame == prev_frame {
            return Ok(Vec::new());
        }

        self.last_timecode_frame = Some(curr_frame);

        if curr_frame < prev_frame
            || curr_frame.saturating_sub(prev_frame) > self.policy.chase_jump_threshold_frames
        {
            return Ok(vec![
                self.perform_chase_jump(prev_frame, curr_frame, now_ms),
            ]);
        }

        let mut crossed: Vec<(u64, CueNumber, Timecode)> = self
            .cues
            .values()
            .filter(|entry| entry.enabled)
            .filter_map(|entry| match entry.trigger_mode {
                CueTriggerMode::TimecodeTrigger { target } => {
                    let target_frame = target.to_total_frames();
                    if target_frame > prev_frame && target_frame <= curr_frame {
                        Some((target_frame, entry.number, target))
                    } else {
                        None
                    }
                }
                CueTriggerMode::ManualGo
                | CueTriggerMode::AutoFollow { .. }
                | CueTriggerMode::AutoContinue { .. } => None,
            })
            .collect();
        crossed.sort_by_key(|(frame, num, _)| (*frame, *num));

        let mut events = Vec::new();
        for (_, cue_num, target_tc) in crossed {
            if self.triggered_timecode_cues.insert(cue_num)
                && let Some(ev) =
                    self.fire_cue(cue_num, TriggerReason::TimecodeCrossed(target_tc), now_ms)
            {
                events.push(ev);
            }
        }
        Ok(events)
    }

    pub fn trigger_panic_fade_out(
        &mut self,
        now_ms: u64,
    ) -> Result<CueExecutionEvent, CueListError> {
        if matches!(
            self.phase,
            PlaybackPhase::PanicFading { .. } | PlaybackPhase::PanicHalted
        ) {
            return Err(CueListError::AlreadyInPanic);
        }
        let interrupted_cue = match self.phase {
            PlaybackPhase::Running { active_cue, .. } => Some(active_cue),
            PlaybackPhase::Standby { armed_cue } => Some(armed_cue),
            PlaybackPhase::Idle
            | PlaybackPhase::PanicFading { .. }
            | PlaybackPhase::PanicHalted => None,
        };
        self.pending_auto_triggers.clear();
        let fade_duration_ms = self.policy.panic_fade_out_ms;
        self.phase = PlaybackPhase::PanicFading {
            started_at_ms: now_ms,
            fade_duration_ms,
            remaining_ms: fade_duration_ms,
            interrupted_cue,
        };
        Ok(CueExecutionEvent::PanicFadeStarted {
            interrupted_cue,
            fade_duration_ms,
            diagnostic: format!("已启动急停淡出，持续时长 {fade_duration_ms} 毫秒"),
        })
    }

    pub fn recover_from_panic(
        &mut self,
        rearm_cue: Option<CueNumber>,
    ) -> Result<CueExecutionEvent, CueListError> {
        match self.phase {
            PlaybackPhase::PanicFading { .. } => return Err(CueListError::PanicFadeStillRunning),
            PlaybackPhase::PanicHalted => {}
            PlaybackPhase::Idle | PlaybackPhase::Standby { .. } | PlaybackPhase::Running { .. } => {
                return Err(CueListError::NotInPanic);
            }
        }
        let armed_cue = match rearm_cue {
            Some(num) => {
                let entry = self.cues.get(&num).ok_or(CueListError::CueNotFound(num))?;
                if !entry.enabled {
                    return Err(CueListError::CueDisabled(num));
                }
                Some(num)
            }
            None => self.first_enabled_cue(),
        };
        self.last_go_accepted_ms = None;
        self.pending_auto_triggers.clear();
        self.phase = match armed_cue {
            Some(cue) => PlaybackPhase::Standby { armed_cue: cue },
            None => PlaybackPhase::Idle,
        };
        let diagnostic = match armed_cue {
            Some(cue) => format!("已解除急停锁定并重新预备场景编号 {cue}"),
            None => "已解除急停锁定并返回空闲状态".to_string(),
        };
        Ok(CueExecutionEvent::PanicRecovered {
            armed_cue,
            diagnostic,
        })
    }

    fn first_enabled_cue(&self) -> Option<CueNumber> {
        self.cues
            .values()
            .find(|entry| entry.enabled)
            .map(|entry| entry.number)
    }

    fn next_enabled_cue_after(&self, current: CueNumber) -> Option<CueNumber> {
        self.cues
            .range((
                std::ops::Bound::Excluded(current),
                std::ops::Bound::Unbounded,
            ))
            .find(|(_, entry)| entry.enabled)
            .map(|(num, _)| *num)
    }

    fn collect_exact_timecode_cues(&self, frame: u64) -> Vec<(CueNumber, Timecode)> {
        self.cues
            .values()
            .filter(|entry| entry.enabled)
            .filter_map(|entry| match entry.trigger_mode {
                CueTriggerMode::TimecodeTrigger { target } if target.to_total_frames() == frame => {
                    Some((entry.number, target))
                }
                _ => None,
            })
            .collect()
    }

    fn fire_cue(
        &mut self,
        cue_num: CueNumber,
        reason: TriggerReason,
        timestamp_ms: u64,
    ) -> Option<CueExecutionEvent> {
        let entry = self.cues.get(&cue_num)?.clone();
        if !entry.enabled {
            return None;
        }
        for (param, val) in &entry.parameter_overrides {
            self.active_parameters.insert(param.clone(), *val);
        }
        self.active_scene_id = Some(entry.scene_id.clone());
        let fade_complete_at_ms = timestamp_ms.saturating_add(entry.fade_in_ms);
        let hold_complete_at_ms = fade_complete_at_ms.saturating_add(entry.hold_ms);
        let next_cue = self.next_enabled_cue_after(cue_num);
        self.phase = PlaybackPhase::Running {
            active_cue: cue_num,
            next_cue,
            cue_started_at_ms: timestamp_ms,
            fade_complete_at_ms,
        };

        if let Some(next_num) = next_cue
            && let Some(next_entry) = self.cues.get(&next_num)
        {
            match next_entry.trigger_mode {
                CueTriggerMode::AutoFollow { delay_ms } => {
                    self.pending_auto_triggers.push(PendingAutoTrigger {
                        cue: next_num,
                        reason: TriggerReason::AutoFollow,
                        scheduled_at_ms: hold_complete_at_ms.saturating_add(delay_ms),
                    });
                }
                CueTriggerMode::AutoContinue { delay_ms } => {
                    self.pending_auto_triggers.push(PendingAutoTrigger {
                        cue: next_num,
                        reason: TriggerReason::AutoContinue,
                        scheduled_at_ms: timestamp_ms.saturating_add(delay_ms),
                    });
                }
                CueTriggerMode::ManualGo | CueTriggerMode::TimecodeTrigger { .. } => {}
            }
        }

        let reason_text = match reason {
            TriggerReason::ManualGo => "手动推进".to_string(),
            TriggerReason::AutoFollow => "自动跟随".to_string(),
            TriggerReason::AutoContinue => "自动续接".to_string(),
            TriggerReason::TimecodeCrossed(tc) => format!("时间码跨越 {tc}"),
        };
        Some(CueExecutionEvent::CueTriggered {
            cue: cue_num,
            scene_id: entry.scene_id,
            reason,
            timestamp_ms,
            diagnostic: format!(
                "场景队列 {cue_num}（「{}」）已由{reason_text}触发",
                entry.label
            ),
        })
    }

    fn perform_chase_jump(
        &mut self,
        from_frame: u64,
        to_frame: u64,
        now_ms: u64,
    ) -> CueExecutionEvent {
        self.pending_auto_triggers.clear();
        self.triggered_timecode_cues.clear();
        self.active_parameters.clear();
        self.active_scene_id = None;

        let mut tc_cues: Vec<(u64, CueNumber)> = self
            .cues
            .values()
            .filter(|entry| entry.enabled)
            .filter_map(|entry| match entry.trigger_mode {
                CueTriggerMode::TimecodeTrigger { target } => {
                    Some((target.to_total_frames(), entry.number))
                }
                CueTriggerMode::ManualGo
                | CueTriggerMode::AutoFollow { .. }
                | CueTriggerMode::AutoContinue { .. } => None,
            })
            .collect();
        tc_cues.sort_by_key(|(frame, num)| (*frame, *num));

        let mut skipped_cues = Vec::new();
        let mut settled_cue = None;

        for (target_frame, cue_num) in tc_cues {
            if target_frame <= to_frame {
                self.triggered_timecode_cues.insert(cue_num);
                if target_frame > from_frame {
                    skipped_cues.push(cue_num);
                }
                if let Some(entry) = self.cues.get(&cue_num) {
                    for (param, val) in &entry.parameter_overrides {
                        self.active_parameters.insert(param.clone(), *val);
                    }
                    self.active_scene_id = Some(entry.scene_id.clone());
                    settled_cue = Some(cue_num);
                }
            }
        }

        self.phase = match settled_cue {
            Some(cue) => PlaybackPhase::Running {
                active_cue: cue,
                next_cue: self.next_enabled_cue_after(cue),
                cue_started_at_ms: now_ms,
                fade_complete_at_ms: now_ms,
            },
            None => match self.first_enabled_cue() {
                Some(cue) => PlaybackPhase::Standby { armed_cue: cue },
                None => PlaybackPhase::Idle,
            },
        };

        let direction = if to_frame < from_frame {
            "回跳"
        } else {
            "前跳"
        };
        CueExecutionEvent::ChaseJumpSilentCatchup {
            from_frame,
            to_frame,
            settled_cue,
            skipped_cues,
            active_parameters: self.active_parameters.clone(),
            diagnostic: format!(
                "检测到时间码{direction}（第 {from_frame} 帧至第 {to_frame} 帧），已完成静默状态追赶"
            ),
        }
    }
}

#[cfg(test)]
mod tests;
