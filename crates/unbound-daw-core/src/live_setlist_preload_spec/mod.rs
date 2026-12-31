use std::collections::{BTreeMap, VecDeque};
use std::fmt;

#[cfg(test)]
mod tests;

pub const LIVE_SETLIST_PRELOAD_SPEC_EXT_KEY: &str = "live_setlist_preload_spec_v1";
pub const LIVE_SETLIST_PRELOAD_SCHEMA_V1: u16 = 1;
pub const DEFAULT_MIN_CROSSFADE_MS: u32 = 5;
pub const DEFAULT_MAX_CROSSFADE_MS: u32 = 30_000;
pub const DEFAULT_MAX_AUDIT_EVENTS: usize = 256;
pub const DEFAULT_PRELOAD_RESERVE_LOOKAHEAD: usize = 2;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreloadRole {
    Current,
    Next,
    Reserve,
    Evicted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreloadSlotState {
    Empty,
    Loading { progress_permille: u16 },
    Ready,
    Active,
    Cooldown,
    Failed { code: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchQuantizeMode {
    Immediate,
    NextBeat,
    NextBarBoundary,
    NextCuePoint,
    EndOfSong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreemptionPolicy {
    CancelLowestPriority,
    RejectIfActiveSwitching,
    PreemptReserveFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackSwitchPhase {
    Idle,
    Armed,
    Crossfading,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackReason {
    TargetNotReady,
    TargetFailed,
    BudgetExceeded,
    ManualAbort,
    CuePointMissed,
}

impl RollbackReason {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::TargetNotReady => "目标曲目尚未预加载完成",
            Self::TargetFailed => "目标曲目预加载失败",
            Self::BudgetExceeded => "预加载内存预算不足",
            Self::ManualAbort => "用户手动取消切换",
            Self::CuePointMissed => "已错过目标提示点",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuePoint {
    pub id: String,
    pub label: String,
    pub beat_position: u64,
    pub bar_index: u32,
    pub is_transition_safe: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetlistTrackSpec {
    pub track_id: String,
    pub title: String,
    pub memory_bytes: u64,
    pub tempo_bpm_milli: u32,
    pub beats_per_bar: u8,
    pub duration_beats: u64,
    pub priority: u8,
    pub cue_points: Vec<CuePoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreloadBudgetConfig {
    pub current_slot_cap_bytes: u64,
    pub next_slot_cap_bytes: u64,
    pub reserve_pool_cap_bytes: u64,
    pub total_memory_cap_bytes: u64,
    pub reserve_lookahead_count: usize,
    pub default_crossfade_ms: u32,
    pub max_audit_events: usize,
    pub preemption_policy: PreemptionPolicy,
    pub rollback_on_failure: bool,
}

impl PreloadBudgetConfig {
    pub fn validate(&self) -> Result<(), PreloadSpecError> {
        if self.current_slot_cap_bytes == 0 {
            return Err(PreloadSpecError::InvalidBudget {
                reason: String::from("当前曲目槽位内存上限必须大于零"),
            });
        }
        if self.next_slot_cap_bytes == 0 {
            return Err(PreloadSpecError::InvalidBudget {
                reason: String::from("下一曲目槽位内存上限必须大于零"),
            });
        }
        if self.total_memory_cap_bytes == 0 {
            return Err(PreloadSpecError::InvalidBudget {
                reason: String::from("总内存上限必须大于零"),
            });
        }
        let max_single = self.current_slot_cap_bytes.max(self.next_slot_cap_bytes);
        if self.total_memory_cap_bytes < max_single {
            return Err(PreloadSpecError::InvalidBudget {
                reason: String::from("总内存上限不得小于单个活跃或预加载槽位上限"),
            });
        }
        if self.default_crossfade_ms < DEFAULT_MIN_CROSSFADE_MS
            || self.default_crossfade_ms > DEFAULT_MAX_CROSSFADE_MS
        {
            return Err(PreloadSpecError::InvalidBudget {
                reason: format!(
                    "默认交叉淡化时长必须在 {DEFAULT_MIN_CROSSFADE_MS}ms 至 {DEFAULT_MAX_CROSSFADE_MS}ms 之间"
                ),
            });
        }
        if self.max_audit_events == 0 {
            return Err(PreloadSpecError::InvalidBudget {
                reason: String::from("审计日志容量上限必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreloadSlot {
    pub track_id: String,
    pub role: PreloadRole,
    pub state: PreloadSlotState,
    pub allocated_bytes: u64,
    pub priority: u8,
    pub last_touch_seq: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportPosition {
    pub track_id: String,
    pub current_beat: u64,
    pub current_bar: u32,
    pub beat_in_bar: u8,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSwitchPlan {
    pub from_track_id: String,
    pub to_track_id: String,
    pub quantize_mode: SwitchQuantizeMode,
    pub target_beat: u64,
    pub target_cue_id: Option<String>,
    pub crossfade_ms: u32,
    pub requested_at_ms: u64,
    pub phase: PlaybackSwitchPhase,
    pub is_preemption: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemorySnapshot {
    pub current_used_bytes: u64,
    pub next_used_bytes: u64,
    pub reserve_used_bytes: u64,
    pub total_used_bytes: u64,
    pub total_cap_bytes: u64,
    pub headroom_bytes: u64,
    pub evicted_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    SetlistLoaded,
    PreloadScheduled,
    PreloadProgress,
    PreloadReady,
    PreloadFailed,
    SlotEvicted,
    SwitchArmed,
    SwitchPreempted,
    SwitchStarted,
    SwitchCommitted,
    SwitchRolledBack,
    BudgetReclaimed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub kind: AuditEventKind,
    pub track_id: String,
    pub detail: String,
    pub digest_after: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreloadSpecError {
    EmptySetlist,
    DuplicateTrackId {
        track_id: String,
    },
    TrackNotFound {
        track_id: String,
    },
    InvalidBudget {
        reason: String,
    },
    InvalidTrackSpec {
        track_id: String,
        reason: String,
    },
    InvalidCuePoint {
        track_id: String,
        cue_id: String,
        reason: String,
    },
    MemoryCapExceeded {
        required_bytes: u64,
        available_bytes: u64,
        track_id: String,
    },
    TargetNotReady {
        track_id: String,
        state: String,
    },
    SwitchAlreadyInProgress {
        active_to_track_id: String,
    },
    NoPendingSwitch,
    InvalidProgress {
        progress_permille: u16,
    },
    InvalidTransition {
        from: String,
        to: String,
    },
    InvalidTimestamp {
        provided_ms: u64,
        last_ms: u64,
    },
}

impl fmt::Display for PreloadSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySetlist => write!(f, "演出曲目单不能为空"),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "曲目单存在重复标识：{track_id}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未在演出曲目单中找到曲目：{track_id}")
            }
            Self::InvalidBudget { reason } => {
                write!(f, "内存预算配置无效：{reason}")
            }
            Self::InvalidTrackSpec { track_id, reason } => {
                write!(f, "曲目规格无效（{track_id}）：{reason}")
            }
            Self::InvalidCuePoint {
                track_id,
                cue_id,
                reason,
            } => {
                write!(f, "提示点无效（{track_id}/{cue_id}）：{reason}")
            }
            Self::MemoryCapExceeded {
                required_bytes,
                available_bytes,
                track_id,
            } => {
                write!(
                    f,
                    "曲目 {track_id} 所需内存 {required_bytes} 字节超出可用预算 {available_bytes} 字节"
                )
            }
            Self::TargetNotReady { track_id, state } => {
                write!(f, "目标曲目 {track_id} 当前状态为 {state}，尚未就绪")
            }
            Self::SwitchAlreadyInProgress { active_to_track_id } => {
                write!(f, "当前已有进行中的切歌计划，目标为 {active_to_track_id}")
            }
            Self::NoPendingSwitch => write!(f, "当前不存在待执行的切歌计划"),
            Self::InvalidProgress { progress_permille } => {
                write!(f, "预加载进度 {progress_permille} 超出合法范围 0..=1000")
            }
            Self::InvalidTransition { from, to } => {
                write!(f, "非法状态转移：无法从 {from} 转移至 {to}")
            }
            Self::InvalidTimestamp {
                provided_ms,
                last_ms,
            } => {
                write!(
                    f,
                    "时间戳不可单调回退：收到 {provided_ms}ms，小于上次记录 {last_ms}ms"
                )
            }
        }
    }
}

impl std::error::Error for PreloadSpecError {}

#[derive(Debug, Clone)]
pub struct SetlistPreloadStateMachine {
    schema_version: u16,
    config: PreloadBudgetConfig,
    tracks: Vec<SetlistTrackSpec>,
    track_index: BTreeMap<String, usize>,
    slots: BTreeMap<String, PreloadSlot>,
    current_track_id: Option<String>,
    next_track_id: Option<String>,
    pending_switch: Option<PendingSwitchPlan>,
    last_committed_track_id: Option<String>,
    last_timestamp_ms: u64,
    seq_counter: u64,
    eviction_counter: usize,
    audit_log: VecDeque<AuditEvent>,
}

impl SetlistPreloadStateMachine {
    pub fn new(
        tracks: Vec<SetlistTrackSpec>,
        config: PreloadBudgetConfig,
        initial_track_id: &str,
        start_ms: u64,
    ) -> Result<Self, PreloadSpecError> {
        config.validate()?;
        if tracks.is_empty() {
            return Err(PreloadSpecError::EmptySetlist);
        }

        let mut track_index = BTreeMap::new();
        for (idx, track) in tracks.iter().enumerate() {
            validate_track_spec(track)?;
            if track_index.contains_key(&track.track_id) {
                return Err(PreloadSpecError::DuplicateTrackId {
                    track_id: track.track_id.clone(),
                });
            }
            track_index.insert(track.track_id.clone(), idx);
        }

        let Some(&initial_idx) = track_index.get(initial_track_id) else {
            return Err(PreloadSpecError::TrackNotFound {
                track_id: initial_track_id.to_string(),
            });
        };
        let initial_memory_bytes = tracks[initial_idx].memory_bytes;
        let initial_priority = tracks[initial_idx].priority;
        if initial_memory_bytes > config.current_slot_cap_bytes
            || initial_memory_bytes > config.total_memory_cap_bytes
        {
            return Err(PreloadSpecError::MemoryCapExceeded {
                required_bytes: initial_memory_bytes,
                available_bytes: config
                    .current_slot_cap_bytes
                    .min(config.total_memory_cap_bytes),
                track_id: tracks[initial_idx].track_id.clone(),
            });
        }

        let mut machine = Self {
            schema_version: LIVE_SETLIST_PRELOAD_SCHEMA_V1,
            config,
            tracks,
            track_index,
            slots: BTreeMap::new(),
            current_track_id: Some(initial_track_id.to_string()),
            next_track_id: None,
            pending_switch: None,
            last_committed_track_id: Some(initial_track_id.to_string()),
            last_timestamp_ms: start_ms,
            seq_counter: 0,
            eviction_counter: 0,
            audit_log: VecDeque::new(),
        };

        let init_seq = machine.next_seq();
        machine.slots.insert(
            initial_track_id.to_string(),
            PreloadSlot {
                track_id: initial_track_id.to_string(),
                role: PreloadRole::Current,
                state: PreloadSlotState::Active,
                allocated_bytes: initial_memory_bytes,
                priority: initial_priority,
                last_touch_seq: init_seq,
                pinned: true,
            },
        );
        machine.record_event(
            start_ms,
            AuditEventKind::SetlistLoaded,
            initial_track_id,
            format!("已加载演出曲目单，共 {} 首", machine.tracks.len()),
        );
        machine.update_next_track_pointer();
        let _ = machine.refresh_preload_window(start_ms)?;
        Ok(machine)
    }

    pub fn schema_version(&self) -> u16 {
        self.schema_version
    }

    pub fn config(&self) -> &PreloadBudgetConfig {
        &self.config
    }

    pub fn current_track_id(&self) -> Option<&str> {
        self.current_track_id.as_deref()
    }

    pub fn next_track_id(&self) -> Option<&str> {
        self.next_track_id.as_deref()
    }

    pub fn pending_switch(&self) -> Option<&PendingSwitchPlan> {
        self.pending_switch.as_ref()
    }

    pub fn slot(&self, track_id: &str) -> Option<&PreloadSlot> {
        self.slots.get(track_id)
    }

    pub fn audit_events(&self) -> Vec<AuditEvent> {
        self.audit_log.iter().cloned().collect()
    }

    pub fn memory_snapshot(&self) -> MemorySnapshot {
        let mut current_used = 0u64;
        let mut next_used = 0u64;
        let mut reserve_used = 0u64;

        for slot in self.slots.values() {
            match slot.role {
                PreloadRole::Current => {
                    current_used = current_used.saturating_add(slot.allocated_bytes)
                }
                PreloadRole::Next => next_used = next_used.saturating_add(slot.allocated_bytes),
                PreloadRole::Reserve => {
                    reserve_used = reserve_used.saturating_add(slot.allocated_bytes)
                }
                PreloadRole::Evicted => {}
            }
        }

        let total_used = current_used
            .saturating_add(next_used)
            .saturating_add(reserve_used);
        let headroom = self
            .config
            .total_memory_cap_bytes
            .saturating_sub(total_used);

        MemorySnapshot {
            current_used_bytes: current_used,
            next_used_bytes: next_used,
            reserve_used_bytes: reserve_used,
            total_used_bytes: total_used,
            total_cap_bytes: self.config.total_memory_cap_bytes,
            headroom_bytes: headroom,
            evicted_count: self.eviction_counter,
        }
    }

    pub fn refresh_preload_window(
        &mut self,
        now_ms: u64,
    ) -> Result<MemorySnapshot, PreloadSpecError> {
        self.check_timestamp(now_ms)?;
        let Some(current_id) = self.current_track_id.clone() else {
            return Err(PreloadSpecError::EmptySetlist);
        };
        let Some(&current_idx) = self.track_index.get(&current_id) else {
            return Err(PreloadSpecError::TrackNotFound {
                track_id: current_id,
            });
        };

        let mut desired: Vec<(String, PreloadRole)> = Vec::new();
        if let Some(pending) = &self.pending_switch {
            if pending.to_track_id != current_id {
                desired.push((pending.to_track_id.clone(), PreloadRole::Next));
            }
        } else if current_idx + 1 < self.tracks.len() {
            desired.push((
                self.tracks[current_idx + 1].track_id.clone(),
                PreloadRole::Next,
            ));
        }

        let mut lookahead_added = 0usize;
        let mut cursor = current_idx + 1;
        while cursor < self.tracks.len() && lookahead_added < self.config.reserve_lookahead_count {
            let candidate_id = self.tracks[cursor].track_id.clone();
            cursor += 1;
            if candidate_id == current_id || desired.iter().any(|(id, _)| id == &candidate_id) {
                continue;
            }
            desired.push((candidate_id, PreloadRole::Reserve));
            lookahead_added += 1;
        }

        let protected_target = self.pending_switch.as_ref().map(|p| p.to_track_id.clone());

        for (track_id, role) in desired {
            let Some(&idx) = self.track_index.get(&track_id) else {
                continue;
            };
            let track_bytes = self.tracks[idx].memory_bytes;
            let track_priority = self.tracks[idx].priority;
            let role_cap = match role {
                PreloadRole::Current => self.config.current_slot_cap_bytes,
                PreloadRole::Next => self.config.next_slot_cap_bytes,
                PreloadRole::Reserve => self.config.reserve_pool_cap_bytes,
                PreloadRole::Evicted => 0,
            };

            if track_bytes > role_cap {
                if role == PreloadRole::Reserve {
                    continue;
                }
                return Err(PreloadSpecError::MemoryCapExceeded {
                    required_bytes: track_bytes,
                    available_bytes: role_cap,
                    track_id,
                });
            }

            let touch_seq = self.next_seq();
            if let Some(existing) = self.slots.get_mut(&track_id) {
                if existing.role != PreloadRole::Evicted {
                    existing.role = role;
                    existing.pinned = role == PreloadRole::Next
                        && protected_target.as_deref() == Some(track_id.as_str());
                    existing.last_touch_seq = touch_seq;
                    continue;
                }
            }

            let reclaimed = self.ensure_memory_for(
                track_bytes,
                role,
                track_priority,
                &current_id,
                protected_target.as_deref(),
                now_ms,
            )?;
            if reclaimed > 0 {
                self.record_event(
                    now_ms,
                    AuditEventKind::BudgetReclaimed,
                    &track_id,
                    format!("为预加载回收 {reclaimed} 字节"),
                );
            }

            let snap = self.memory_snapshot();
            let role_used = match role {
                PreloadRole::Current => snap.current_used_bytes,
                PreloadRole::Next => snap.next_used_bytes,
                PreloadRole::Reserve => snap.reserve_used_bytes,
                PreloadRole::Evicted => 0,
            };
            if role_used.saturating_add(track_bytes) > role_cap
                || snap.total_used_bytes.saturating_add(track_bytes)
                    > self.config.total_memory_cap_bytes
            {
                if role == PreloadRole::Reserve {
                    continue;
                }
                return Err(PreloadSpecError::MemoryCapExceeded {
                    required_bytes: track_bytes,
                    available_bytes: snap.headroom_bytes.min(role_cap.saturating_sub(role_used)),
                    track_id,
                });
            }

            let seq = self.next_seq();
            self.slots.insert(
                track_id.clone(),
                PreloadSlot {
                    track_id: track_id.clone(),
                    role,
                    state: PreloadSlotState::Loading {
                        progress_permille: 0,
                    },
                    allocated_bytes: track_bytes,
                    priority: track_priority,
                    last_touch_seq: seq,
                    pinned: role == PreloadRole::Next
                        && protected_target.as_deref() == Some(track_id.as_str()),
                },
            );
            self.record_event(
                now_ms,
                AuditEventKind::PreloadScheduled,
                &track_id,
                format!("已安排预加载，占用 {track_bytes} 字节"),
            );
        }

        self.update_next_track_pointer();
        Ok(self.memory_snapshot())
    }

    pub fn advance_preload_progress(
        &mut self,
        track_id: &str,
        progress_permille: u16,
        now_ms: u64,
    ) -> Result<PreloadSlotState, PreloadSpecError> {
        self.check_timestamp(now_ms)?;
        if progress_permille > 1000 {
            return Err(PreloadSpecError::InvalidProgress { progress_permille });
        }
        let seq = self.next_seq();
        let new_state = {
            let Some(slot) = self.slots.get_mut(track_id) else {
                return Err(PreloadSpecError::TrackNotFound {
                    track_id: track_id.to_string(),
                });
            };
            match slot.state {
                PreloadSlotState::Active => {
                    return Err(PreloadSpecError::InvalidTransition {
                        from: String::from("活跃播放中"),
                        to: String::from("加载进度更新"),
                    });
                }
                PreloadSlotState::Failed { .. } => {
                    return Err(PreloadSpecError::InvalidTransition {
                        from: String::from("加载失败"),
                        to: String::from("加载进度更新"),
                    });
                }
                PreloadSlotState::Empty
                | PreloadSlotState::Loading { .. }
                | PreloadSlotState::Ready
                | PreloadSlotState::Cooldown => {
                    let state = if progress_permille == 1000 {
                        PreloadSlotState::Ready
                    } else {
                        PreloadSlotState::Loading { progress_permille }
                    };
                    slot.state = state;
                    slot.last_touch_seq = seq;
                    state
                }
            }
        };

        if matches!(new_state, PreloadSlotState::Ready) {
            self.record_event(
                now_ms,
                AuditEventKind::PreloadReady,
                track_id,
                String::from("曲目预加载就绪"),
            );
        } else {
            self.record_event(
                now_ms,
                AuditEventKind::PreloadProgress,
                track_id,
                format!("预加载进度更新至 {progress_permille}‰"),
            );
        }

        Ok(new_state)
    }

    pub fn mark_track_failed(
        &mut self,
        track_id: &str,
        code: u16,
        now_ms: u64,
    ) -> Result<(), PreloadSpecError> {
        self.check_timestamp(now_ms)?;
        let seq = self.next_seq();
        let Some(slot) = self.slots.get_mut(track_id) else {
            return Err(PreloadSpecError::TrackNotFound {
                track_id: track_id.to_string(),
            });
        };
        if slot.state == PreloadSlotState::Active {
            return Err(PreloadSpecError::InvalidTransition {
                from: String::from("活跃播放中"),
                to: String::from("加载失败"),
            });
        }
        slot.state = PreloadSlotState::Failed { code };
        slot.last_touch_seq = seq;

        self.record_event(
            now_ms,
            AuditEventKind::PreloadFailed,
            track_id,
            format!("预加载失败，错误码 {code}"),
        );

        let should_rollback = self.config.rollback_on_failure
            && self
                .pending_switch
                .as_ref()
                .is_some_and(|p| p.to_track_id == track_id);
        if should_rollback {
            let _ = self.rollback_switch(RollbackReason::TargetFailed, now_ms)?;
        }
        Ok(())
    }

    pub fn request_switch(
        &mut self,
        to_track_id: &str,
        quantize_mode: SwitchQuantizeMode,
        pos: &TransportPosition,
        crossfade_ms: Option<u32>,
        cue_id: Option<&str>,
    ) -> Result<PendingSwitchPlan, PreloadSpecError> {
        self.check_timestamp(pos.timestamp_ms)?;
        let Some(current_id) = self.current_track_id.clone() else {
            return Err(PreloadSpecError::EmptySetlist);
        };
        if pos.track_id != current_id {
            return Err(PreloadSpecError::InvalidTransition {
                from: pos.track_id.clone(),
                to: current_id,
            });
        }
        if !self.track_index.contains_key(to_track_id) {
            return Err(PreloadSpecError::TrackNotFound {
                track_id: to_track_id.to_string(),
            });
        }
        if to_track_id == current_id {
            return Err(PreloadSpecError::InvalidTransition {
                from: current_id,
                to: String::from("自身曲目切换"),
            });
        }

        let fade_ms = crossfade_ms.unwrap_or(self.config.default_crossfade_ms);
        if fade_ms < DEFAULT_MIN_CROSSFADE_MS || fade_ms > DEFAULT_MAX_CROSSFADE_MS {
            return Err(PreloadSpecError::InvalidBudget {
                reason: format!(
                    "交叉淡化时长必须在 {DEFAULT_MIN_CROSSFADE_MS}ms 至 {DEFAULT_MAX_CROSSFADE_MS}ms 之间"
                ),
            });
        }

        let mut is_preemption = false;
        if let Some(active_plan) = self.pending_switch.clone() {
            match self.config.preemption_policy {
                PreemptionPolicy::RejectIfActiveSwitching => {
                    return Err(PreloadSpecError::SwitchAlreadyInProgress {
                        active_to_track_id: active_plan.to_track_id,
                    });
                }
                PreemptionPolicy::CancelLowestPriority | PreemptionPolicy::PreemptReserveFirst => {
                    is_preemption = true;
                    if let Some(old_slot) = self.slots.get_mut(&active_plan.to_track_id) {
                        old_slot.pinned = false;
                        if old_slot.role == PreloadRole::Next {
                            old_slot.role = PreloadRole::Reserve;
                        }
                    }
                    self.record_event(
                        pos.timestamp_ms,
                        AuditEventKind::SwitchPreempted,
                        to_track_id,
                        format!("跳曲抢占原有目标 {}", active_plan.to_track_id),
                    );
                }
            }
        }

        let Some(&from_idx) = self.track_index.get(&current_id) else {
            return Err(PreloadSpecError::TrackNotFound {
                track_id: current_id,
            });
        };
        let from_track = &self.tracks[from_idx];
        let (target_beat, resolved_cue_id) =
            compute_quantized_target(from_track, pos, quantize_mode, cue_id)?;

        let plan = PendingSwitchPlan {
            from_track_id: current_id.clone(),
            to_track_id: to_track_id.to_string(),
            quantize_mode,
            target_beat,
            target_cue_id: resolved_cue_id,
            crossfade_ms: fade_ms,
            requested_at_ms: pos.timestamp_ms,
            phase: PlaybackSwitchPhase::Armed,
            is_preemption,
        };
        self.pending_switch = Some(plan.clone());
        self.next_track_id = Some(to_track_id.to_string());

        let _ = self.refresh_preload_window(pos.timestamp_ms)?;

        self.record_event(
            pos.timestamp_ms,
            AuditEventKind::SwitchArmed,
            to_track_id,
            format!("已锁定切换目标至第 {target_beat} 拍"),
        );

        Ok(plan)
    }

    pub fn evaluate_transport_tick(
        &mut self,
        pos: &TransportPosition,
    ) -> Result<PlaybackSwitchPhase, PreloadSpecError> {
        self.check_timestamp(pos.timestamp_ms)?;
        let Some(plan) = self.pending_switch.clone() else {
            return Ok(PlaybackSwitchPhase::Idle);
        };
        if plan.phase != PlaybackSwitchPhase::Armed {
            return Ok(plan.phase);
        }
        if pos.current_beat < plan.target_beat {
            return Ok(PlaybackSwitchPhase::Armed);
        }

        let target_state = self
            .slots
            .get(&plan.to_track_id)
            .map(|s| s.state)
            .unwrap_or(PreloadSlotState::Empty);

        match target_state {
            PreloadSlotState::Ready => {
                if let Some(pending) = &mut self.pending_switch {
                    pending.phase = PlaybackSwitchPhase::Crossfading;
                }
                self.record_event(
                    pos.timestamp_ms,
                    AuditEventKind::SwitchStarted,
                    &plan.to_track_id,
                    format!(
                        "到达量化拍点 {}，开始 {}ms 交叉淡化",
                        plan.target_beat, plan.crossfade_ms
                    ),
                );
                Ok(PlaybackSwitchPhase::Crossfading)
            }
            PreloadSlotState::Failed { .. } => {
                if self.config.rollback_on_failure {
                    let _ = self.rollback_switch(RollbackReason::TargetFailed, pos.timestamp_ms)?;
                    Ok(PlaybackSwitchPhase::RolledBack)
                } else {
                    Err(PreloadSpecError::TargetNotReady {
                        track_id: plan.to_track_id,
                        state: String::from("加载失败"),
                    })
                }
            }
            PreloadSlotState::Empty
            | PreloadSlotState::Loading { .. }
            | PreloadSlotState::Cooldown
            | PreloadSlotState::Active => {
                if self.config.rollback_on_failure {
                    let _ =
                        self.rollback_switch(RollbackReason::TargetNotReady, pos.timestamp_ms)?;
                    Ok(PlaybackSwitchPhase::RolledBack)
                } else {
                    Err(PreloadSpecError::TargetNotReady {
                        track_id: plan.to_track_id,
                        state: slot_state_zh(target_state).to_string(),
                    })
                }
            }
        }
    }

    pub fn commit_switch(&mut self, now_ms: u64) -> Result<String, PreloadSpecError> {
        self.check_timestamp(now_ms)?;
        let Some(plan) = self.pending_switch.take() else {
            return Err(PreloadSpecError::NoPendingSwitch);
        };
        if plan.phase != PlaybackSwitchPhase::Crossfading {
            self.pending_switch = Some(plan);
            return Err(PreloadSpecError::InvalidTransition {
                from: String::from("未处于交叉淡化阶段"),
                to: String::from("提交切歌"),
            });
        }

        let seq_old = self.next_seq();
        if let Some(old_slot) = self.slots.get_mut(&plan.from_track_id) {
            old_slot.role = PreloadRole::Reserve;
            old_slot.state = PreloadSlotState::Cooldown;
            old_slot.pinned = false;
            old_slot.last_touch_seq = seq_old;
        }

        let seq_new = self.next_seq();
        if let Some(new_slot) = self.slots.get_mut(&plan.to_track_id) {
            new_slot.role = PreloadRole::Current;
            new_slot.state = PreloadSlotState::Active;
            new_slot.pinned = true;
            new_slot.last_touch_seq = seq_new;
        } else {
            return Err(PreloadSpecError::TrackNotFound {
                track_id: plan.to_track_id,
            });
        }

        self.current_track_id = Some(plan.to_track_id.clone());
        self.last_committed_track_id = Some(plan.to_track_id.clone());
        self.update_next_track_pointer();

        self.record_event(
            now_ms,
            AuditEventKind::SwitchCommitted,
            &plan.to_track_id,
            format!(
                "已完成无缝切歌：{} -> {}",
                plan.from_track_id, plan.to_track_id
            ),
        );

        let _ = self.refresh_preload_window(now_ms)?;
        Ok(plan.to_track_id)
    }

    pub fn rollback_switch(
        &mut self,
        reason: RollbackReason,
        now_ms: u64,
    ) -> Result<String, PreloadSpecError> {
        self.check_timestamp(now_ms)?;
        let Some(plan) = self.pending_switch.take() else {
            return Err(PreloadSpecError::NoPendingSwitch);
        };

        let seq = self.next_seq();
        if let Some(old_slot) = self.slots.get_mut(&plan.from_track_id) {
            old_slot.role = PreloadRole::Current;
            old_slot.state = PreloadSlotState::Active;
            old_slot.pinned = true;
            old_slot.last_touch_seq = seq;
        }
        if let Some(target_slot) = self.slots.get_mut(&plan.to_track_id) {
            target_slot.pinned = false;
            if target_slot.role == PreloadRole::Next {
                target_slot.role = PreloadRole::Reserve;
            }
        }

        self.current_track_id = Some(plan.from_track_id.clone());
        self.update_next_track_pointer();

        self.record_event(
            now_ms,
            AuditEventKind::SwitchRolledBack,
            &plan.from_track_id,
            format!("切歌回退保护触发：{}，保留当前曲目", reason.as_zh()),
        );

        Ok(plan.from_track_id)
    }

    pub fn verify_invariants(&self) -> Result<(), PreloadSpecError> {
        self.config.validate()?;
        let snap = self.memory_snapshot();
        if snap.total_used_bytes > self.config.total_memory_cap_bytes {
            return Err(PreloadSpecError::MemoryCapExceeded {
                required_bytes: snap.total_used_bytes,
                available_bytes: self.config.total_memory_cap_bytes,
                track_id: String::from("总内存池"),
            });
        }
        if snap.current_used_bytes > self.config.current_slot_cap_bytes {
            return Err(PreloadSpecError::MemoryCapExceeded {
                required_bytes: snap.current_used_bytes,
                available_bytes: self.config.current_slot_cap_bytes,
                track_id: String::from("当前槽位"),
            });
        }
        if snap.next_used_bytes > self.config.next_slot_cap_bytes {
            return Err(PreloadSpecError::MemoryCapExceeded {
                required_bytes: snap.next_used_bytes,
                available_bytes: self.config.next_slot_cap_bytes,
                track_id: String::from("下一槽位"),
            });
        }
        if snap.reserve_used_bytes > self.config.reserve_pool_cap_bytes {
            return Err(PreloadSpecError::MemoryCapExceeded {
                required_bytes: snap.reserve_used_bytes,
                available_bytes: self.config.reserve_pool_cap_bytes,
                track_id: String::from("预备池"),
            });
        }

        let active_count = self
            .slots
            .values()
            .filter(|s| s.state == PreloadSlotState::Active)
            .count();
        if active_count != 1 {
            return Err(PreloadSpecError::InvalidTransition {
                from: format!("活跃槽位数 {active_count}"),
                to: String::from("期望唯一活跃槽位"),
            });
        }
        if let Some(current_id) = &self.current_track_id {
            let Some(slot) = self.slots.get(current_id) else {
                return Err(PreloadSpecError::TrackNotFound {
                    track_id: current_id.clone(),
                });
            };
            if slot.state != PreloadSlotState::Active || slot.role != PreloadRole::Current {
                return Err(PreloadSpecError::InvalidTransition {
                    from: slot_state_zh(slot.state).to_string(),
                    to: String::from("当前活跃曲目"),
                });
            }
        }
        Ok(())
    }

    pub fn state_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_u16(&mut hash, self.schema_version);
        hash_opt_str(&mut hash, self.current_track_id.as_deref());
        hash_opt_str(&mut hash, self.next_track_id.as_deref());
        hash_opt_str(&mut hash, self.last_committed_track_id.as_deref());
        hash_u64(&mut hash, self.seq_counter);
        hash_u64(&mut hash, self.eviction_counter as u64);

        if let Some(plan) = &self.pending_switch {
            hash_u8(&mut hash, 1);
            hash_str(&mut hash, &plan.from_track_id);
            hash_str(&mut hash, &plan.to_track_id);
            hash_u64(&mut hash, plan.target_beat);
            hash_u32(&mut hash, plan.crossfade_ms);
            hash_u8(&mut hash, phase_code(plan.phase));
            hash_u8(&mut hash, u8::from(plan.is_preemption));
        } else {
            hash_u8(&mut hash, 0);
        }

        for (track_id, slot) in &self.slots {
            hash_str(&mut hash, track_id);
            hash_u8(&mut hash, role_code(slot.role));
            hash_u16(&mut hash, state_code(slot.state));
            hash_u64(&mut hash, slot.allocated_bytes);
            hash_u8(&mut hash, slot.priority);
            hash_u8(&mut hash, u8::from(slot.pinned));
        }
        hash
    }

    fn ensure_memory_for(
        &mut self,
        required_bytes: u64,
        target_role: PreloadRole,
        candidate_priority: u8,
        current_id: &str,
        protected_target: Option<&str>,
        now_ms: u64,
    ) -> Result<u64, PreloadSpecError> {
        let role_cap = match target_role {
            PreloadRole::Current => self.config.current_slot_cap_bytes,
            PreloadRole::Next => self.config.next_slot_cap_bytes,
            PreloadRole::Reserve => self.config.reserve_pool_cap_bytes,
            PreloadRole::Evicted => 0,
        };

        let mut reclaimed = 0u64;
        loop {
            let snap = self.memory_snapshot();
            let role_used = match target_role {
                PreloadRole::Current => snap.current_used_bytes,
                PreloadRole::Next => snap.next_used_bytes,
                PreloadRole::Reserve => snap.reserve_used_bytes,
                PreloadRole::Evicted => 0,
            };
            let need_total = snap.total_used_bytes.saturating_add(required_bytes)
                > self.config.total_memory_cap_bytes;
            let need_role = role_used.saturating_add(required_bytes) > role_cap;

            if !need_total && !need_role {
                break;
            }

            let victim = self
                .slots
                .values()
                .filter(|s| {
                    s.track_id != current_id
                        && Some(s.track_id.as_str()) != protected_target
                        && !s.pinned
                        && s.role != PreloadRole::Evicted
                        && (!need_role || s.role == target_role || need_total)
                        && (target_role != PreloadRole::Reserve || s.priority < candidate_priority)
                })
                .min_by_key(|s| {
                    let role_rank = match (self.config.preemption_policy, s.role) {
                        (PreemptionPolicy::PreemptReserveFirst, PreloadRole::Reserve) => 0u8,
                        (PreemptionPolicy::PreemptReserveFirst, PreloadRole::Next) => 1u8,
                        (_, PreloadRole::Reserve) => 0u8,
                        (_, PreloadRole::Next) => 1u8,
                        _ => 2u8,
                    };
                    (role_rank, s.priority, s.last_touch_seq)
                })
                .map(|s| s.track_id.clone());

            let Some(victim_id) = victim else {
                break;
            };

            let freed = if let Some(slot) = self.slots.get_mut(&victim_id) {
                let bytes = slot.allocated_bytes;
                slot.role = PreloadRole::Evicted;
                slot.state = PreloadSlotState::Empty;
                slot.allocated_bytes = 0;
                slot.pinned = false;
                bytes
            } else {
                0
            };

            if freed > 0 {
                reclaimed = reclaimed.saturating_add(freed);
                self.eviction_counter = self.eviction_counter.saturating_add(1);
                self.record_event(
                    now_ms,
                    AuditEventKind::SlotEvicted,
                    &victim_id,
                    format!("内存预算紧张，已回收槽位 {freed} 字节"),
                );
            } else {
                break;
            }
        }
        Ok(reclaimed)
    }

    fn update_next_track_pointer(&mut self) {
        if let Some(plan) = &self.pending_switch {
            self.next_track_id = Some(plan.to_track_id.clone());
            return;
        }
        self.next_track_id = self
            .current_track_id
            .as_deref()
            .and_then(|id| self.track_index.get(id))
            .and_then(|&idx| self.tracks.get(idx + 1))
            .map(|t| t.track_id.clone());
    }

    fn check_timestamp(&mut self, now_ms: u64) -> Result<(), PreloadSpecError> {
        if now_ms < self.last_timestamp_ms {
            return Err(PreloadSpecError::InvalidTimestamp {
                provided_ms: now_ms,
                last_ms: self.last_timestamp_ms,
            });
        }
        self.last_timestamp_ms = now_ms;
        Ok(())
    }

    fn next_seq(&mut self) -> u64 {
        self.seq_counter = self.seq_counter.saturating_add(1);
        self.seq_counter
    }

    fn record_event(
        &mut self,
        timestamp_ms: u64,
        kind: AuditEventKind,
        track_id: &str,
        detail: String,
    ) {
        let seq = self.next_seq();
        let digest_after = self.state_digest();
        if self.audit_log.len() >= self.config.max_audit_events {
            let _ = self.audit_log.pop_front();
        }
        self.audit_log.push_back(AuditEvent {
            seq,
            timestamp_ms,
            kind,
            track_id: track_id.to_string(),
            detail,
            digest_after,
        });
    }
}

fn validate_track_spec(track: &SetlistTrackSpec) -> Result<(), PreloadSpecError> {
    if track.track_id.trim().is_empty() {
        return Err(PreloadSpecError::InvalidTrackSpec {
            track_id: track.track_id.clone(),
            reason: String::from("曲目标识不能为空"),
        });
    }
    if track.memory_bytes == 0 {
        return Err(PreloadSpecError::InvalidTrackSpec {
            track_id: track.track_id.clone(),
            reason: String::from("曲目预加载内存占用必须大于零"),
        });
    }
    if track.tempo_bpm_milli == 0 {
        return Err(PreloadSpecError::InvalidTrackSpec {
            track_id: track.track_id.clone(),
            reason: String::from("曲目速度 BPM 必须大于零"),
        });
    }
    if track.beats_per_bar == 0 {
        return Err(PreloadSpecError::InvalidTrackSpec {
            track_id: track.track_id.clone(),
            reason: String::from("每小节拍数必须大于零"),
        });
    }
    if track.duration_beats == 0 {
        return Err(PreloadSpecError::InvalidTrackSpec {
            track_id: track.track_id.clone(),
            reason: String::from("曲目总拍数必须大于零"),
        });
    }
    let mut prev_beat = 0u64;
    for (idx, cue) in track.cue_points.iter().enumerate() {
        if cue.id.trim().is_empty() {
            return Err(PreloadSpecError::InvalidCuePoint {
                track_id: track.track_id.clone(),
                cue_id: cue.id.clone(),
                reason: String::from("提示点标识不能为空"),
            });
        }
        if cue.beat_position > track.duration_beats {
            return Err(PreloadSpecError::InvalidCuePoint {
                track_id: track.track_id.clone(),
                cue_id: cue.id.clone(),
                reason: String::from("提示点拍位超出曲目总拍数"),
            });
        }
        if idx > 0 && cue.beat_position < prev_beat {
            return Err(PreloadSpecError::InvalidCuePoint {
                track_id: track.track_id.clone(),
                cue_id: cue.id.clone(),
                reason: String::from("提示点必须按拍位单调递增排列"),
            });
        }
        prev_beat = cue.beat_position;
    }
    Ok(())
}

fn compute_quantized_target(
    from_track: &SetlistTrackSpec,
    pos: &TransportPosition,
    quantize_mode: SwitchQuantizeMode,
    cue_id: Option<&str>,
) -> Result<(u64, Option<String>), PreloadSpecError> {
    let beats_per_bar = u64::from(from_track.beats_per_bar);
    match quantize_mode {
        SwitchQuantizeMode::Immediate => Ok((pos.current_beat, None)),
        SwitchQuantizeMode::NextBeat => Ok((pos.current_beat.saturating_add(1), None)),
        SwitchQuantizeMode::NextBarBoundary => {
            let remainder = pos.current_beat % beats_per_bar;
            let next_bar_beat = if remainder == 0 {
                pos.current_beat.saturating_add(beats_per_bar)
            } else {
                pos.current_beat.saturating_add(beats_per_bar - remainder)
            };
            Ok((next_bar_beat.min(from_track.duration_beats), None))
        }
        SwitchQuantizeMode::NextCuePoint => {
            if let Some(requested_id) = cue_id {
                let Some(cue) = from_track.cue_points.iter().find(|c| c.id == requested_id) else {
                    return Err(PreloadSpecError::InvalidCuePoint {
                        track_id: from_track.track_id.clone(),
                        cue_id: requested_id.to_string(),
                        reason: String::from("未找到指定的提示点"),
                    });
                };
                if cue.beat_position < pos.current_beat {
                    return Err(PreloadSpecError::InvalidCuePoint {
                        track_id: from_track.track_id.clone(),
                        cue_id: requested_id.to_string(),
                        reason: String::from("指定提示点已过期"),
                    });
                }
                return Ok((cue.beat_position, Some(cue.id.clone())));
            }
            if let Some(cue) = from_track
                .cue_points
                .iter()
                .find(|c| c.is_transition_safe && c.beat_position >= pos.current_beat)
            {
                return Ok((cue.beat_position, Some(cue.id.clone())));
            }
            let remainder = pos.current_beat % beats_per_bar;
            let fallback_beat = if remainder == 0 {
                pos.current_beat.saturating_add(beats_per_bar)
            } else {
                pos.current_beat.saturating_add(beats_per_bar - remainder)
            };
            Ok((fallback_beat.min(from_track.duration_beats), None))
        }
        SwitchQuantizeMode::EndOfSong => Ok((from_track.duration_beats, None)),
    }
}

fn slot_state_zh(state: PreloadSlotState) -> &'static str {
    match state {
        PreloadSlotState::Empty => "空槽位",
        PreloadSlotState::Loading { .. } => "加载中",
        PreloadSlotState::Ready => "已就绪",
        PreloadSlotState::Active => "活跃播放中",
        PreloadSlotState::Cooldown => "冷却保留",
        PreloadSlotState::Failed { .. } => "加载失败",
    }
}

fn role_code(role: PreloadRole) -> u8 {
    match role {
        PreloadRole::Current => 1,
        PreloadRole::Next => 2,
        PreloadRole::Reserve => 3,
        PreloadRole::Evicted => 4,
    }
}

fn phase_code(phase: PlaybackSwitchPhase) -> u8 {
    match phase {
        PlaybackSwitchPhase::Idle => 0,
        PlaybackSwitchPhase::Armed => 1,
        PlaybackSwitchPhase::Crossfading => 2,
        PlaybackSwitchPhase::Committed => 3,
        PlaybackSwitchPhase::RolledBack => 4,
    }
}

fn state_code(state: PreloadSlotState) -> u16 {
    match state {
        PreloadSlotState::Empty => 0,
        PreloadSlotState::Loading { progress_permille } => {
            1000u16.saturating_add(progress_permille)
        }
        PreloadSlotState::Ready => 2,
        PreloadSlotState::Active => 3,
        PreloadSlotState::Cooldown => 4,
        PreloadSlotState::Failed { code } => 5000u16.saturating_add(code),
    }
}

fn hash_u8(hash: &mut u64, value: u8) {
    *hash ^= u64::from(value);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn hash_u16(hash: &mut u64, value: u16) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_u32(hash: &mut u64, value: u32) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_u64(hash, value.len() as u64);
    for byte in value.bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_opt_str(hash: &mut u64, value: Option<&str>) {
    match value {
        Some(text) => {
            hash_u8(hash, 1);
            hash_str(hash, text);
        }
        None => hash_u8(hash, 0),
    }
}
