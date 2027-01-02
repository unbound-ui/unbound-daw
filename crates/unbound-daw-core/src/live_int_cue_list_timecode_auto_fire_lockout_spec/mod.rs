use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimecodeFps {
    Fps24,
    Fps25,
    Fps2997,
    Fps30,
    Fps50,
    Fps60,
}

impl TimecodeFps {
    pub fn frames_to_ms(self, frames: u64) -> u64 {
        match self {
            Self::Fps24 => frames.saturating_mul(1000) / 24,
            Self::Fps25 => frames.saturating_mul(40),
            Self::Fps2997 => frames.saturating_mul(1001) / 30,
            Self::Fps30 => frames.saturating_mul(1000) / 30,
            Self::Fps50 => frames.saturating_mul(20),
            Self::Fps60 => frames.saturating_mul(1000) / 60,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps",
            Self::Fps25 => "25 fps",
            Self::Fps2997 => "29.97 fps",
            Self::Fps30 => "30 fps",
            Self::Fps50 => "50 fps",
            Self::Fps60 => "60 fps",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueListConfig {
    pub lockout_window_ms: u64,
    pub fire_tolerance_early_ms: u64,
    pub fire_tolerance_late_ms: u64,
    pub allow_rearm_on_backward_seek: bool,
    pub backward_seek_rearm_threshold_ms: u64,
    pub max_cues: usize,
    pub manual_takeover_pauses_auto_fire: bool,
    pub auto_skip_missed_after_late_window: bool,
}

impl Default for CueListConfig {
    fn default() -> Self {
        Self {
            lockout_window_ms: 500,
            fire_tolerance_early_ms: 15,
            fire_tolerance_late_ms: 120,
            allow_rearm_on_backward_seek: false,
            backward_seek_rearm_threshold_ms: 1000,
            max_cues: 2048,
            manual_takeover_pauses_auto_fire: true,
            auto_skip_missed_after_late_window: true,
        }
    }
}

impl CueListConfig {
    pub fn validate(&self) -> Result<(), CueTimecodeError> {
        if self.lockout_window_ms < 50 || self.lockout_window_ms > 60_000 {
            return Err(CueTimecodeError::InvalidConfig(
                "闭锁窗口时长必须在 50 至 60000 毫秒之间".to_string(),
            ));
        }
        if self.fire_tolerance_early_ms > 5_000 {
            return Err(CueTimecodeError::InvalidConfig(
                "提前触发容差不得超过 5000 毫秒".to_string(),
            ));
        }
        if self.fire_tolerance_late_ms > 10_000 {
            return Err(CueTimecodeError::InvalidConfig(
                "滞后触发容差不得超过 10000 毫秒".to_string(),
            ));
        }
        if self.max_cues == 0 || self.max_cues > 100_000 {
            return Err(CueTimecodeError::InvalidConfig(
                "提示列表最大容量必须在 1 至 100000 之间".to_string(),
            ));
        }
        if self.allow_rearm_on_backward_seek && self.backward_seek_rearm_threshold_ms == 0 {
            return Err(CueTimecodeError::InvalidConfig(
                "启用回退重武装时回退阈值必须大于 0 毫秒".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueItem {
    pub cue_id: String,
    pub label: String,
    pub trigger_time_ms: u64,
    pub lockout_override_ms: Option<u64>,
    pub auto_fire_enabled: bool,
    pub priority: u16,
    pub tags: BTreeSet<String>,
}

impl CueItem {
    pub fn new(cue_id: &str, label: &str, trigger_time_ms: u64) -> Self {
        Self {
            cue_id: cue_id.to_string(),
            label: label.to_string(),
            trigger_time_ms,
            lockout_override_ms: None,
            auto_fire_enabled: true,
            priority: 100,
            tags: BTreeSet::new(),
        }
    }

    pub fn effective_lockout_ms(&self, global_default_ms: u64) -> u64 {
        self.lockout_override_ms.unwrap_or(global_default_ms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerSource {
    TimecodeAuto,
    ManualFire,
    ManualTakeoverFire,
}

impl TriggerSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::TimecodeAuto => "时间码自动触发",
            Self::ManualFire => "手动触发",
            Self::ManualTakeoverFire => "手动接管强制触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TakeoverMode {
    AutoFollow,
    ManualOverride,
    Frozen,
}

impl TakeoverMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::AutoFollow => "自动跟随",
            Self::ManualOverride => "手动接管",
            Self::Frozen => "冻结锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueStatus {
    Armed,
    LockedOut {
        until_ms: u64,
    },
    Fired {
        fired_at_ms: u64,
        trigger_source: TriggerSource,
        lockout_until_ms: u64,
    },
    ManuallySkipped {
        skipped_at_ms: u64,
        reason: String,
    },
    Missed {
        detected_at_ms: u64,
    },
    Disarmed,
}

impl CueStatus {
    pub fn state_label(&self) -> &'static str {
        match self {
            Self::Armed => "待触发",
            Self::LockedOut { .. } => "闭锁中",
            Self::Fired { .. } => "已触发",
            Self::ManuallySkipped { .. } => "已手动跳过",
            Self::Missed { .. } => "已错过",
            Self::Disarmed => "已解除武装",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Fired { .. } | Self::ManuallySkipped { .. } | Self::Missed { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueAction {
    Fire {
        source: TriggerSource,
        lockout_until_ms: u64,
    },
    BlockedByLockout {
        remaining_ms: u64,
    },
    SkippedManual,
    MarkedMissed,
    Rearmed,
    Ignored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueFireDecision {
    pub cue_id: String,
    pub action: CueAction,
    pub timecode_ms: u64,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditEventKind {
    CueRegistered,
    CueRemoved,
    CueAutoFired,
    CueManualFired,
    CueBlockedLockout,
    CueManuallySkipped,
    CueMissed,
    CueRearmed,
    TakeoverChanged,
    BackwardSeekDetected,
    CursorAdvanced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueAuditEvent {
    pub seq: u64,
    pub timecode_ms: u64,
    pub cue_id: Option<String>,
    pub kind: AuditEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueTimecodeError {
    InvalidConfig(String),
    InvalidCueId(String),
    DuplicateCueId(String),
    CueNotFound(String),
    CapacityExceeded { max: usize },
    LockoutActive { cue_id: String, remaining_ms: u64 },
    AlreadyTerminal { cue_id: String, state: String },
    TakeoverModeBlocked { mode: TakeoverMode },
}

impl fmt::Display for CueTimecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{}", msg),
            Self::InvalidCueId(id) => write!(f, "提示编号无效：{}", id),
            Self::DuplicateCueId(id) => write!(f, "提示编号重复：{}", id),
            Self::CueNotFound(id) => write!(f, "未找到提示项：{}", id),
            Self::CapacityExceeded { max } => {
                write!(f, "提示列表已达容量上限：{}", max)
            }
            Self::LockoutActive {
                cue_id,
                remaining_ms,
            } => write!(
                f,
                "提示项 {} 处于防误触闭锁窗口内，剩余 {} 毫秒",
                cue_id, remaining_ms
            ),
            Self::AlreadyTerminal { cue_id, state } => {
                write!(
                    f,
                    "提示项 {} 已处于终态（{}），无法执行该操作",
                    cue_id, state
                )
            }
            Self::TakeoverModeBlocked { mode } => {
                write!(
                    f,
                    "当前接管模式为{}，不允许执行该自动触发操作",
                    mode.label()
                )
            }
        }
    }
}

impl std::error::Error for CueTimecodeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CueRecord {
    item: CueItem,
    status: CueStatus,
    fire_count: u64,
    last_lockout_until_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueListSummary {
    pub total_cues: usize,
    pub armed_count: usize,
    pub locked_out_count: usize,
    pub fired_count: usize,
    pub manually_skipped_count: usize,
    pub missed_count: usize,
    pub disarmed_count: usize,
    pub takeover_mode: TakeoverMode,
    pub next_cue_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CueListController {
    config: CueListConfig,
    cues: BTreeMap<String, CueRecord>,
    timeline_index: BTreeMap<u64, BTreeSet<String>>,
    cursor_cue_id: Option<String>,
    takeover_mode: TakeoverMode,
    last_timecode_ms: Option<u64>,
    global_lockout_until_ms: Option<u64>,
    audit_log: Vec<CueAuditEvent>,
    next_audit_seq: u64,
}

impl CueListController {
    pub fn new(config: CueListConfig) -> Result<Self, CueTimecodeError> {
        config.validate()?;
        Ok(Self {
            config,
            cues: BTreeMap::new(),
            timeline_index: BTreeMap::new(),
            cursor_cue_id: None,
            takeover_mode: TakeoverMode::AutoFollow,
            last_timecode_ms: None,
            global_lockout_until_ms: None,
            audit_log: Vec::new(),
            next_audit_seq: 1,
        })
    }

    pub fn config(&self) -> &CueListConfig {
        &self.config
    }

    pub fn takeover_mode(&self) -> TakeoverMode {
        self.takeover_mode
    }

    pub fn cursor_cue_id(&self) -> Option<&str> {
        self.cursor_cue_id.as_deref()
    }

    pub fn global_lockout_until_ms(&self) -> Option<u64> {
        self.global_lockout_until_ms
    }

    pub fn register_cue(&mut self, item: CueItem) -> Result<(), CueTimecodeError> {
        let trimmed = item.cue_id.trim();
        if trimmed.is_empty() {
            return Err(CueTimecodeError::InvalidCueId("编号不能为空".to_string()));
        }
        if self.cues.contains_key(trimmed) {
            return Err(CueTimecodeError::DuplicateCueId(trimmed.to_string()));
        }
        if self.cues.len() >= self.config.max_cues {
            return Err(CueTimecodeError::CapacityExceeded {
                max: self.config.max_cues,
            });
        }
        if let Some(override_ms) = item.lockout_override_ms
            && (override_ms < 50 || override_ms > 60_000)
        {
            return Err(CueTimecodeError::InvalidConfig(
                "单条提示闭锁覆盖时长必须在 50 至 60000 毫秒之间".to_string(),
            ));
        }

        let cue_id = trimmed.to_string();
        let trigger_time_ms = item.trigger_time_ms;
        let initial_status = if item.auto_fire_enabled {
            CueStatus::Armed
        } else {
            CueStatus::Disarmed
        };
        let mut normalized = item;
        normalized.cue_id = cue_id.clone();

        self.cues.insert(
            cue_id.clone(),
            CueRecord {
                item: normalized,
                status: initial_status,
                fire_count: 0,
                last_lockout_until_ms: None,
            },
        );
        self.timeline_index
            .entry(trigger_time_ms)
            .or_default()
            .insert(cue_id.clone());

        self.push_audit(
            trigger_time_ms,
            Some(cue_id),
            AuditEventKind::CueRegistered,
            "已注册演出提示项".to_string(),
        );
        self.refresh_cursor(trigger_time_ms);
        Ok(())
    }

    pub fn remove_cue(&mut self, cue_id: &str) -> Result<CueItem, CueTimecodeError> {
        let record = self
            .cues
            .remove(cue_id)
            .ok_or_else(|| CueTimecodeError::CueNotFound(cue_id.to_string()))?;
        let ts = record.item.trigger_time_ms;
        if let Some(bucket) = self.timeline_index.get_mut(&ts) {
            bucket.remove(cue_id);
            if bucket.is_empty() {
                self.timeline_index.remove(&ts);
            }
        }
        self.push_audit(
            self.last_timecode_ms.unwrap_or(ts),
            Some(cue_id.to_string()),
            AuditEventKind::CueRemoved,
            "已移除演出提示项".to_string(),
        );
        self.refresh_cursor(self.last_timecode_ms.unwrap_or(0));
        Ok(record.item)
    }

    pub fn set_cue_auto_fire(
        &mut self,
        cue_id: &str,
        enabled: bool,
    ) -> Result<(), CueTimecodeError> {
        let record = self
            .cues
            .get_mut(cue_id)
            .ok_or_else(|| CueTimecodeError::CueNotFound(cue_id.to_string()))?;
        record.item.auto_fire_enabled = enabled;
        if !record.status.is_terminal() {
            record.status = if enabled {
                CueStatus::Armed
            } else {
                CueStatus::Disarmed
            };
        }
        self.refresh_cursor(self.last_timecode_ms.unwrap_or(0));
        Ok(())
    }

    pub fn set_takeover_mode(
        &mut self,
        mode: TakeoverMode,
        timecode_ms: u64,
    ) -> Result<(), CueTimecodeError> {
        let prev = self.takeover_mode;
        self.takeover_mode = mode;
        if prev != mode {
            self.push_audit(
                timecode_ms,
                None,
                AuditEventKind::TakeoverChanged,
                format!("接管模式由{}切换为{}", prev.label(), mode.label()),
            );
        }
        Ok(())
    }

    pub fn evaluate_timecode(
        &mut self,
        timecode_ms: u64,
    ) -> Result<Vec<CueFireDecision>, CueTimecodeError> {
        if let Some(prev_ms) = self.last_timecode_ms
            && timecode_ms < prev_ms
        {
            let delta = prev_ms.saturating_sub(timecode_ms);
            self.push_audit(
                timecode_ms,
                None,
                AuditEventKind::BackwardSeekDetected,
                format!("检测到时间码回退 {} 毫秒", delta),
            );
            if self.config.allow_rearm_on_backward_seek
                && delta >= self.config.backward_seek_rearm_threshold_ms
            {
                let rearmed_ids = self.rearm_after_backward_seek(timecode_ms);
                for id in rearmed_ids {
                    self.push_audit(
                        timecode_ms,
                        Some(id),
                        AuditEventKind::CueRearmed,
                        "因时间码大幅回退已自动重武装".to_string(),
                    );
                }
                if self
                    .global_lockout_until_ms
                    .is_some_and(|until| timecode_ms < until)
                {
                    self.global_lockout_until_ms = None;
                }
            }
        }
        self.last_timecode_ms = Some(timecode_ms);

        let ordered_ids = self.ordered_cue_ids();
        let mut decisions = Vec::new();

        for cue_id in ordered_ids {
            let (trigger_ms, auto_enabled, effective_lockout_ms, status_snapshot, last_lockout) =
                match self.cues.get(&cue_id) {
                    Some(rec) => (
                        rec.item.trigger_time_ms,
                        rec.item.auto_fire_enabled,
                        rec.item.effective_lockout_ms(self.config.lockout_window_ms),
                        rec.status.clone(),
                        rec.last_lockout_until_ms,
                    ),
                    None => continue,
                };

            if !auto_enabled {
                continue;
            }

            if let CueStatus::Fired {
                lockout_until_ms, ..
            } = status_snapshot
            {
                if timecode_ms < lockout_until_ms {
                    let remaining_ms = lockout_until_ms.saturating_sub(timecode_ms);
                    self.push_audit(
                        timecode_ms,
                        Some(cue_id.clone()),
                        AuditEventKind::CueBlockedLockout,
                        format!("防误触闭锁窗口拦截二次触发，剩余 {} 毫秒", remaining_ms),
                    );
                    decisions.push(CueFireDecision {
                        cue_id,
                        action: CueAction::BlockedByLockout { remaining_ms },
                        timecode_ms,
                        reason: "提示项处于闭锁窗口内，已拦截重复自动触发".to_string(),
                    });
                }
                continue;
            }

            if matches!(
                status_snapshot,
                CueStatus::ManuallySkipped { .. } | CueStatus::Missed { .. } | CueStatus::Disarmed
            ) {
                continue;
            }

            if let Some(lockout_until) = last_lockout
                && timecode_ms < lockout_until
                && matches!(status_snapshot, CueStatus::LockedOut { .. })
            {
                let remaining_ms = lockout_until.saturating_sub(timecode_ms);
                self.push_audit(
                    timecode_ms,
                    Some(cue_id.clone()),
                    AuditEventKind::CueBlockedLockout,
                    format!("单条闭锁状态生效，剩余 {} 毫秒", remaining_ms),
                );
                decisions.push(CueFireDecision {
                    cue_id,
                    action: CueAction::BlockedByLockout { remaining_ms },
                    timecode_ms,
                    reason: "单条提示闭锁窗口未结束".to_string(),
                });
                continue;
            }

            let window_start = trigger_ms.saturating_sub(self.config.fire_tolerance_early_ms);
            let window_end = trigger_ms.saturating_add(self.config.fire_tolerance_late_ms);

            if timecode_ms < window_start {
                continue;
            }

            if timecode_ms > window_end {
                if self.config.auto_skip_missed_after_late_window
                    && matches!(
                        status_snapshot,
                        CueStatus::Armed | CueStatus::LockedOut { .. }
                    )
                {
                    if let Some(rec) = self.cues.get_mut(&cue_id) {
                        rec.status = CueStatus::Missed {
                            detected_at_ms: timecode_ms,
                        };
                    }
                    self.push_audit(
                        timecode_ms,
                        Some(cue_id.clone()),
                        AuditEventKind::CueMissed,
                        "时间码已超过滞后容差窗口，自动标记为已错过".to_string(),
                    );
                    decisions.push(CueFireDecision {
                        cue_id,
                        action: CueAction::MarkedMissed,
                        timecode_ms,
                        reason: "超过滞后触发容差窗口，已自动跳过".to_string(),
                    });
                }
                continue;
            }

            if self.takeover_mode == TakeoverMode::Frozen {
                decisions.push(CueFireDecision {
                    cue_id,
                    action: CueAction::Ignored,
                    timecode_ms,
                    reason: "当前处于冻结锁定模式，已暂停自动触发".to_string(),
                });
                continue;
            }

            if self.takeover_mode == TakeoverMode::ManualOverride
                && self.config.manual_takeover_pauses_auto_fire
            {
                decisions.push(CueFireDecision {
                    cue_id,
                    action: CueAction::Ignored,
                    timecode_ms,
                    reason: "当前处于手动接管模式，已暂停自动触发".to_string(),
                });
                continue;
            }

            if let Some(global_until) = self.global_lockout_until_ms
                && timecode_ms < global_until
            {
                let remaining_ms = global_until.saturating_sub(timecode_ms);
                self.push_audit(
                    timecode_ms,
                    Some(cue_id.clone()),
                    AuditEventKind::CueBlockedLockout,
                    format!("全局防误触闭锁拦截自动触发，剩余 {} 毫秒", remaining_ms),
                );
                decisions.push(CueFireDecision {
                    cue_id,
                    action: CueAction::BlockedByLockout { remaining_ms },
                    timecode_ms,
                    reason: "处于全局闭锁窗口内，已拦截自动触发".to_string(),
                });
                continue;
            }

            let lockout_until_ms = timecode_ms.saturating_add(effective_lockout_ms);
            if let Some(rec) = self.cues.get_mut(&cue_id) {
                rec.status = CueStatus::Fired {
                    fired_at_ms: timecode_ms,
                    trigger_source: TriggerSource::TimecodeAuto,
                    lockout_until_ms,
                };
                rec.fire_count = rec.fire_count.saturating_add(1);
                rec.last_lockout_until_ms = Some(lockout_until_ms);
            }
            self.global_lockout_until_ms = Some(lockout_until_ms);

            self.push_audit(
                timecode_ms,
                Some(cue_id.clone()),
                AuditEventKind::CueAutoFired,
                format!("时间码自动触发成功，闭锁至 {} 毫秒", lockout_until_ms),
            );
            decisions.push(CueFireDecision {
                cue_id,
                action: CueAction::Fire {
                    source: TriggerSource::TimecodeAuto,
                    lockout_until_ms,
                },
                timecode_ms,
                reason: "命中时间码触发窗口，已自动触发并启动闭锁窗口".to_string(),
            });
        }

        self.refresh_cursor(timecode_ms);
        Ok(decisions)
    }

    pub fn manual_fire(
        &mut self,
        cue_id: &str,
        timecode_ms: u64,
        bypass_lockout: bool,
    ) -> Result<CueFireDecision, CueTimecodeError> {
        let (effective_lockout_ms, status_snapshot, last_lockout) = match self.cues.get(cue_id) {
            Some(rec) => (
                rec.item.effective_lockout_ms(self.config.lockout_window_ms),
                rec.status.clone(),
                rec.last_lockout_until_ms,
            ),
            None => return Err(CueTimecodeError::CueNotFound(cue_id.to_string())),
        };

        if !bypass_lockout {
            if let Some(until) = last_lockout
                && timecode_ms < until
            {
                let remaining_ms = until.saturating_sub(timecode_ms);
                self.push_audit(
                    timecode_ms,
                    Some(cue_id.to_string()),
                    AuditEventKind::CueBlockedLockout,
                    format!("手动触发被闭锁窗口拦截，剩余 {} 毫秒", remaining_ms),
                );
                return Err(CueTimecodeError::LockoutActive {
                    cue_id: cue_id.to_string(),
                    remaining_ms,
                });
            }
            if matches!(status_snapshot, CueStatus::ManuallySkipped { .. }) {
                return Err(CueTimecodeError::AlreadyTerminal {
                    cue_id: cue_id.to_string(),
                    state: status_snapshot.state_label().to_string(),
                });
            }
        }

        let source = if bypass_lockout {
            TriggerSource::ManualTakeoverFire
        } else {
            TriggerSource::ManualFire
        };
        let lockout_until_ms = timecode_ms.saturating_add(effective_lockout_ms);

        if let Some(rec) = self.cues.get_mut(cue_id) {
            rec.status = CueStatus::Fired {
                fired_at_ms: timecode_ms,
                trigger_source: source,
                lockout_until_ms,
            };
            rec.fire_count = rec.fire_count.saturating_add(1);
            rec.last_lockout_until_ms = Some(lockout_until_ms);
        }
        self.global_lockout_until_ms = Some(lockout_until_ms);
        self.last_timecode_ms = Some(timecode_ms);

        self.push_audit(
            timecode_ms,
            Some(cue_id.to_string()),
            AuditEventKind::CueManualFired,
            format!("{}，闭锁至 {} 毫秒", source.label(), lockout_until_ms),
        );
        self.refresh_cursor(timecode_ms);

        Ok(CueFireDecision {
            cue_id: cue_id.to_string(),
            action: CueAction::Fire {
                source,
                lockout_until_ms,
            },
            timecode_ms,
            reason: format!("已执行{}", source.label()),
        })
    }

    pub fn manual_skip(
        &mut self,
        cue_id: &str,
        timecode_ms: u64,
        reason: &str,
    ) -> Result<CueFireDecision, CueTimecodeError> {
        let status_snapshot = match self.cues.get(cue_id) {
            Some(rec) => rec.status.clone(),
            None => return Err(CueTimecodeError::CueNotFound(cue_id.to_string())),
        };
        if matches!(status_snapshot, CueStatus::Fired { .. }) {
            return Err(CueTimecodeError::AlreadyTerminal {
                cue_id: cue_id.to_string(),
                state: status_snapshot.state_label().to_string(),
            });
        }

        let skip_reason = if reason.trim().is_empty() {
            "操作员手动跳过接管".to_string()
        } else {
            reason.trim().to_string()
        };

        if let Some(rec) = self.cues.get_mut(cue_id) {
            rec.status = CueStatus::ManuallySkipped {
                skipped_at_ms: timecode_ms,
                reason: skip_reason.clone(),
            };
        }

        self.push_audit(
            timecode_ms,
            Some(cue_id.to_string()),
            AuditEventKind::CueManuallySkipped,
            skip_reason.clone(),
        );
        self.refresh_cursor(timecode_ms);

        Ok(CueFireDecision {
            cue_id: cue_id.to_string(),
            action: CueAction::SkippedManual,
            timecode_ms,
            reason: skip_reason,
        })
    }

    pub fn manual_skip_next(
        &mut self,
        timecode_ms: u64,
        reason: &str,
    ) -> Result<CueFireDecision, CueTimecodeError> {
        let next_id = self
            .next_armed_cue()
            .map(|item| item.cue_id.clone())
            .ok_or_else(|| CueTimecodeError::CueNotFound("当前无待触发提示项".to_string()))?;
        self.manual_skip(&next_id, timecode_ms, reason)
    }

    pub fn rearm_cue(&mut self, cue_id: &str, timecode_ms: u64) -> Result<(), CueTimecodeError> {
        let rec = self
            .cues
            .get_mut(cue_id)
            .ok_or_else(|| CueTimecodeError::CueNotFound(cue_id.to_string()))?;
        rec.status = if rec.item.auto_fire_enabled {
            CueStatus::Armed
        } else {
            CueStatus::Disarmed
        };
        rec.last_lockout_until_ms = None;

        self.push_audit(
            timecode_ms,
            Some(cue_id.to_string()),
            AuditEventKind::CueRearmed,
            "操作员手动重武装提示项".to_string(),
        );
        self.refresh_cursor(timecode_ms);
        Ok(())
    }

    pub fn rearm_all(&mut self, timecode_ms: u64) -> usize {
        let mut count = 0usize;
        for (cue_id, rec) in self.cues.iter_mut() {
            if rec.item.auto_fire_enabled && !matches!(rec.status, CueStatus::Armed) {
                rec.status = CueStatus::Armed;
                rec.last_lockout_until_ms = None;
                count += 1;
                let seq = self.next_audit_seq;
                self.next_audit_seq = self.next_audit_seq.saturating_add(1);
                self.audit_log.push(CueAuditEvent {
                    seq,
                    timecode_ms,
                    cue_id: Some(cue_id.clone()),
                    kind: AuditEventKind::CueRearmed,
                    detail: "批量重武装提示项".to_string(),
                });
            }
        }
        self.global_lockout_until_ms = None;
        self.refresh_cursor(timecode_ms);
        count
    }

    pub fn cue_status(&self, cue_id: &str) -> Option<&CueStatus> {
        self.cues.get(cue_id).map(|r| &r.status)
    }

    pub fn fire_count(&self, cue_id: &str) -> Option<u64> {
        self.cues.get(cue_id).map(|r| r.fire_count)
    }

    pub fn next_armed_cue(&self) -> Option<&CueItem> {
        let ordered = self.ordered_cue_ids();
        for id in ordered {
            if let Some(rec) = self.cues.get(&id)
                && matches!(rec.status, CueStatus::Armed)
            {
                return Some(&rec.item);
            }
        }
        None
    }

    pub fn audit_log(&self) -> &[CueAuditEvent] {
        &self.audit_log
    }

    pub fn summary(&self) -> CueListSummary {
        let mut armed_count = 0usize;
        let mut locked_out_count = 0usize;
        let mut fired_count = 0usize;
        let mut manually_skipped_count = 0usize;
        let mut missed_count = 0usize;
        let mut disarmed_count = 0usize;

        for rec in self.cues.values() {
            match rec.status {
                CueStatus::Armed => armed_count += 1,
                CueStatus::LockedOut { .. } => locked_out_count += 1,
                CueStatus::Fired { .. } => fired_count += 1,
                CueStatus::ManuallySkipped { .. } => manually_skipped_count += 1,
                CueStatus::Missed { .. } => missed_count += 1,
                CueStatus::Disarmed => disarmed_count += 1,
            }
        }

        CueListSummary {
            total_cues: self.cues.len(),
            armed_count,
            locked_out_count,
            fired_count,
            manually_skipped_count,
            missed_count,
            disarmed_count,
            takeover_mode: self.takeover_mode,
            next_cue_id: self.next_armed_cue().map(|c| c.cue_id.clone()),
        }
    }

    fn ordered_cue_ids(&self) -> Vec<String> {
        let mut result = Vec::with_capacity(self.cues.len());
        for ids in self.timeline_index.values() {
            let mut bucket: Vec<(u16, String)> = ids
                .iter()
                .filter_map(|id| self.cues.get(id).map(|rec| (rec.item.priority, id.clone())))
                .collect();
            bucket.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            for (_, id) in bucket {
                result.push(id);
            }
        }
        result
    }

    fn rearm_after_backward_seek(&mut self, timecode_ms: u64) -> Vec<String> {
        let mut rearmed = Vec::new();
        for (cue_id, rec) in self.cues.iter_mut() {
            if rec.item.auto_fire_enabled
                && rec.item.trigger_time_ms >= timecode_ms
                && !matches!(
                    rec.status,
                    CueStatus::Armed | CueStatus::ManuallySkipped { .. }
                )
            {
                rec.status = CueStatus::Armed;
                rec.last_lockout_until_ms = None;
                rearmed.push(cue_id.clone());
            }
        }
        rearmed
    }

    fn refresh_cursor(&mut self, timecode_ms: u64) {
        let next = self.next_armed_cue().map(|c| c.cue_id.clone());
        if next != self.cursor_cue_id {
            self.cursor_cue_id = next.clone();
            self.push_audit(
                timecode_ms,
                next,
                AuditEventKind::CursorAdvanced,
                "待触发游标已更新".to_string(),
            );
        }
    }

    fn push_audit(
        &mut self,
        timecode_ms: u64,
        cue_id: Option<String>,
        kind: AuditEventKind,
        detail: String,
    ) {
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(CueAuditEvent {
            seq,
            timecode_ms,
            cue_id,
            kind,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
