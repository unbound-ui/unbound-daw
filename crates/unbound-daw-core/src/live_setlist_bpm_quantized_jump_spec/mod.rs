use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

const PPQ: u64 = 960;
const MIN_BPM_HUNDREDTHS: u32 = 2000;
const MAX_BPM_HUNDREDTHS: u32 = 30000;
const MAX_TIME_SIG_NUMERATOR: u8 = 64;

pub fn ppq() -> u64 {
    PPQ
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpQuantizeMode {
    Immediate,
    NextBeat,
    NextBar,
    EndOfSection,
    EndOfSong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpReentryPolicy {
    ReplacePending,
    KeepFirst,
    RejectBusy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongPreloadState {
    Unloaded,
    Loading,
    Ready,
    Failed,
}

impl SongPreloadState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unloaded => "未加载",
            Self::Loading => "加载中",
            Self::Ready => "已就绪",
            Self::Failed => "加载失败",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, JumpSpecError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > MAX_TIME_SIG_NUMERATOR || !valid_denom {
            return Err(JumpSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beat_ticks(self) -> Result<u64, JumpSpecError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > MAX_TIME_SIG_NUMERATOR || !valid_denom {
            return Err(JumpSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok((PPQ * 4) / u64::from(self.denominator))
    }

    pub fn bar_ticks(self) -> Result<u64, JumpSpecError> {
        let beat = self.beat_ticks()?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(JumpSpecError::TickOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongSectionSpec {
    pub section_id: u32,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl SongSectionSpec {
    pub fn new(
        section_id: u32,
        name: impl Into<String>,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Self, JumpSpecError> {
        if end_tick <= start_tick {
            return Err(JumpSpecError::InvalidSectionRange {
                section_id,
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            section_id,
            name: name.into(),
            start_tick,
            end_tick,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetlistSongSpec {
    pub song_id: u32,
    pub title: String,
    pub bpm_hundredths: u32,
    pub time_signature: TimeSignature,
    pub total_ticks: u64,
    pub sections: Vec<SongSectionSpec>,
    pub preload_state: SongPreloadState,
}

impl SetlistSongSpec {
    pub fn validate(&self) -> Result<(), JumpSpecError> {
        if self.bpm_hundredths < MIN_BPM_HUNDREDTHS || self.bpm_hundredths > MAX_BPM_HUNDREDTHS {
            return Err(JumpSpecError::InvalidBpm {
                song_id: self.song_id,
                bpm_hundredths: self.bpm_hundredths,
            });
        }
        let _ = self.time_signature.bar_ticks()?;
        if self.total_ticks == 0 {
            return Err(JumpSpecError::InvalidSongLength {
                song_id: self.song_id,
                total_ticks: self.total_ticks,
            });
        }
        let mut prev_end: Option<u64> = None;
        for section in &self.sections {
            if section.end_tick <= section.start_tick || section.end_tick > self.total_ticks {
                return Err(JumpSpecError::InvalidSectionRange {
                    section_id: section.section_id,
                    start_tick: section.start_tick,
                    end_tick: section.end_tick,
                });
            }
            if let Some(last_end) = prev_end
                && section.start_tick < last_end
            {
                return Err(JumpSpecError::OverlappingSections {
                    song_id: self.song_id,
                    section_id: section.section_id,
                });
            }
            prev_end = Some(section.end_tick);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingJumpRequest {
    pub request_id: u64,
    pub source_song_id: u32,
    pub target_song_id: u32,
    pub target_entry_tick: u64,
    pub quantize_mode: JumpQuantizeMode,
    pub requested_at_tick: u64,
    pub trigger_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpQueueOutcome {
    Armed(PendingJumpRequest),
    Replaced {
        previous: PendingJumpRequest,
        current: PendingJumpRequest,
    },
    KeptExisting(PendingJumpRequest),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutedTransition {
    pub request_id: u64,
    pub from_song_id: u32,
    pub to_song_id: u32,
    pub target_entry_tick: u64,
    pub quantize_mode: JumpQuantizeMode,
    pub scheduled_trigger_tick: u64,
    pub executed_at_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpAuditKind {
    Armed,
    Replaced,
    IgnoredKeepFirst,
    RejectedBusy,
    BlockedNotReady,
    Cancelled,
    Executed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpAuditEvent {
    pub seq: u64,
    pub tick: u64,
    pub source_song_id: u32,
    pub target_song_id: u32,
    pub trigger_tick: Option<u64>,
    pub quantize_mode: Option<JumpQuantizeMode>,
    pub kind: JumpAuditKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JumpSpecError {
    EmptySetlist,
    InvalidAuditCapacity,
    DuplicateSongId {
        song_id: u32,
    },
    UnknownSong {
        song_id: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBpm {
        song_id: u32,
        bpm_hundredths: u32,
    },
    InvalidSongLength {
        song_id: u32,
        total_ticks: u64,
    },
    InvalidSectionRange {
        section_id: u32,
        start_tick: u64,
        end_tick: u64,
    },
    OverlappingSections {
        song_id: u32,
        section_id: u32,
    },
    InvalidTargetEntryTick {
        song_id: u32,
        entry_tick: u64,
        total_ticks: u64,
    },
    SectionBoundaryNotFound {
        song_id: u32,
        current_tick: u64,
    },
    TargetSongNotReady {
        song_id: u32,
        state: SongPreloadState,
    },
    TransitionAlreadyPending {
        existing_target_song_id: u32,
        trigger_tick: u64,
    },
    NoPendingTransition,
    TickOverflow,
}

impl Display for JumpSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::EmptySetlist => write!(f, "演出曲目单不能为空"),
            Self::InvalidAuditCapacity => write!(f, "审计事件队列容量必须大于零"),
            Self::DuplicateSongId { song_id } => {
                write!(f, "曲目单中存在重复的曲目编号：{song_id}")
            }
            Self::UnknownSong { song_id } => {
                write!(f, "未找到编号为 {song_id} 的曲目")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号配置：{numerator}/{denominator}"),
            Self::InvalidBpm {
                song_id,
                bpm_hundredths,
            } => write!(
                f,
                "曲目 {song_id} 的速度值超出允许范围（百分之一拍/分：{bpm_hundredths}）"
            ),
            Self::InvalidSongLength {
                song_id,
                total_ticks,
            } => write!(f, "曲目 {song_id} 的总时长刻度无效：{total_ticks}"),
            Self::InvalidSectionRange {
                section_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "段落 {section_id} 的起止刻度无效：起始 {start_tick}，结束 {end_tick}"
            ),
            Self::OverlappingSections {
                song_id,
                section_id,
            } => write!(f, "曲目 {song_id} 的段落 {section_id} 与前序段落重叠或乱序"),
            Self::InvalidTargetEntryTick {
                song_id,
                entry_tick,
                total_ticks,
            } => write!(
                f,
                "目标曲目 {song_id} 的切入刻度 {entry_tick} 超出曲目总时长 {total_ticks}"
            ),
            Self::SectionBoundaryNotFound {
                song_id,
                current_tick,
            } => write!(
                f,
                "曲目 {song_id} 在刻度 {current_tick} 处未找到可用的段落结束边界"
            ),
            Self::TargetSongNotReady { song_id, state } => write!(
                f,
                "目标曲目 {song_id} 尚未预加载就绪（当前状态：{}），已阻止硬切跳转",
                state.label_zh()
            ),
            Self::TransitionAlreadyPending {
                existing_target_song_id,
                trigger_tick,
            } => write!(
                f,
                "已有挂起的跳转目标曲目 {existing_target_song_id}（触发刻度：{trigger_tick}），当前策略拒绝重复入队"
            ),
            Self::NoPendingTransition => write!(f, "当前没有待执行的挂起跳转可供取消"),
            Self::TickOverflow => write!(f, "节拍量化刻度计算发生整数溢出"),
        }
    }
}

impl Error for JumpSpecError {}

pub fn compute_quantized_trigger_tick(
    current_tick: u64,
    mode: JumpQuantizeMode,
    song: &SetlistSongSpec,
) -> Result<u64, JumpSpecError> {
    song.validate()?;
    match mode {
        JumpQuantizeMode::Immediate => Ok(current_tick),
        JumpQuantizeMode::NextBeat => {
            let beat_ticks = song.time_signature.beat_ticks()?;
            if current_tick >= song.total_ticks {
                return Ok(current_tick);
            }
            let next_beat_index = (current_tick / beat_ticks)
                .checked_add(1)
                .ok_or(JumpSpecError::TickOverflow)?;
            let next_tick = next_beat_index
                .checked_mul(beat_ticks)
                .ok_or(JumpSpecError::TickOverflow)?;
            Ok(next_tick.min(song.total_ticks))
        }
        JumpQuantizeMode::NextBar => {
            let bar_ticks = song.time_signature.bar_ticks()?;
            if current_tick >= song.total_ticks {
                return Ok(current_tick);
            }
            let next_bar_index = (current_tick / bar_ticks)
                .checked_add(1)
                .ok_or(JumpSpecError::TickOverflow)?;
            let next_tick = next_bar_index
                .checked_mul(bar_ticks)
                .ok_or(JumpSpecError::TickOverflow)?;
            Ok(next_tick.min(song.total_ticks))
        }
        JumpQuantizeMode::EndOfSection => {
            if let Some(active) = song
                .sections
                .iter()
                .find(|s| s.start_tick <= current_tick && current_tick < s.end_tick)
            {
                return Ok(active.end_tick);
            }
            if let Some(upcoming) = song.sections.iter().find(|s| s.end_tick > current_tick) {
                return Ok(upcoming.end_tick);
            }
            Err(JumpSpecError::SectionBoundaryNotFound {
                song_id: song.song_id,
                current_tick,
            })
        }
        JumpQuantizeMode::EndOfSong => Ok(song.total_ticks.max(current_tick)),
    }
}

pub fn ticks_to_micros(ticks: u64, bpm_hundredths: u32) -> Result<u64, JumpSpecError> {
    if !(MIN_BPM_HUNDREDTHS..=MAX_BPM_HUNDREDTHS).contains(&bpm_hundredths) {
        return Err(JumpSpecError::InvalidBpm {
            song_id: 0,
            bpm_hundredths,
        });
    }
    let numerator = u128::from(ticks)
        .checked_mul(6_000_000_000u128)
        .ok_or(JumpSpecError::TickOverflow)?;
    let denominator = u128::from(PPQ) * u128::from(bpm_hundredths);
    let micros = numerator / denominator;
    u64::try_from(micros).map_err(|_| JumpSpecError::TickOverflow)
}

#[derive(Debug, Clone)]
pub struct SetlistQuantizedJumpController {
    songs: BTreeMap<u32, SetlistSongSpec>,
    active_song_id: u32,
    reentry_policy: JumpReentryPolicy,
    pending: Option<PendingJumpRequest>,
    next_request_id: u64,
    audit_events: VecDeque<JumpAuditEvent>,
    audit_capacity: usize,
    next_audit_seq: u64,
    last_polled_tick: u64,
}

impl SetlistQuantizedJumpController {
    pub fn new(
        songs: Vec<SetlistSongSpec>,
        initial_song_id: u32,
        reentry_policy: JumpReentryPolicy,
        audit_capacity: usize,
    ) -> Result<Self, JumpSpecError> {
        if songs.is_empty() {
            return Err(JumpSpecError::EmptySetlist);
        }
        if audit_capacity == 0 {
            return Err(JumpSpecError::InvalidAuditCapacity);
        }
        let mut song_map = BTreeMap::new();
        for song in songs {
            song.validate()?;
            if song_map.contains_key(&song.song_id) {
                return Err(JumpSpecError::DuplicateSongId {
                    song_id: song.song_id,
                });
            }
            song_map.insert(song.song_id, song);
        }
        if !song_map.contains_key(&initial_song_id) {
            return Err(JumpSpecError::UnknownSong {
                song_id: initial_song_id,
            });
        }
        Ok(Self {
            songs: song_map,
            active_song_id: initial_song_id,
            reentry_policy,
            pending: None,
            next_request_id: 1,
            audit_events: VecDeque::with_capacity(audit_capacity),
            audit_capacity,
            next_audit_seq: 1,
            last_polled_tick: 0,
        })
    }

    pub fn active_song_id(&self) -> u32 {
        self.active_song_id
    }

    pub fn reentry_policy(&self) -> JumpReentryPolicy {
        self.reentry_policy
    }

    pub fn set_reentry_policy(&mut self, policy: JumpReentryPolicy) {
        self.reentry_policy = policy;
    }

    pub fn pending_jump(&self) -> Option<PendingJumpRequest> {
        self.pending
    }

    pub fn last_polled_tick(&self) -> u64 {
        self.last_polled_tick
    }

    pub fn audit_capacity(&self) -> usize {
        self.audit_capacity
    }

    pub fn audit_events(&self) -> &VecDeque<JumpAuditEvent> {
        &self.audit_events
    }

    pub fn song(&self, song_id: u32) -> Option<&SetlistSongSpec> {
        self.songs.get(&song_id)
    }

    pub fn set_song_preload_state(
        &mut self,
        song_id: u32,
        state: SongPreloadState,
    ) -> Result<(), JumpSpecError> {
        let Some(song) = self.songs.get_mut(&song_id) else {
            return Err(JumpSpecError::UnknownSong { song_id });
        };
        song.preload_state = state;
        Ok(())
    }

    pub fn request_jump(
        &mut self,
        current_tick: u64,
        target_song_id: u32,
        target_entry_tick: u64,
        quantize_mode: JumpQuantizeMode,
    ) -> Result<JumpQueueOutcome, JumpSpecError> {
        let source_song_id = self.active_song_id;
        let Some(target_song) = self.songs.get(&target_song_id) else {
            return Err(JumpSpecError::UnknownSong {
                song_id: target_song_id,
            });
        };
        if target_entry_tick > target_song.total_ticks {
            return Err(JumpSpecError::InvalidTargetEntryTick {
                song_id: target_song_id,
                entry_tick: target_entry_tick,
                total_ticks: target_song.total_ticks,
            });
        }
        let target_preload_state = target_song.preload_state;
        if target_preload_state != SongPreloadState::Ready {
            self.push_audit(
                current_tick,
                source_song_id,
                target_song_id,
                None,
                Some(quantize_mode),
                JumpAuditKind::BlockedNotReady,
            );
            return Err(JumpSpecError::TargetSongNotReady {
                song_id: target_song_id,
                state: target_preload_state,
            });
        }

        let Some(active_song) = self.songs.get(&source_song_id) else {
            return Err(JumpSpecError::UnknownSong {
                song_id: source_song_id,
            });
        };
        let trigger_tick =
            compute_quantized_trigger_tick(current_tick, quantize_mode, active_song)?;

        if let Some(existing) = self.pending {
            match self.reentry_policy {
                JumpReentryPolicy::ReplacePending => {
                    let request = self.allocate_request(
                        source_song_id,
                        target_song_id,
                        target_entry_tick,
                        quantize_mode,
                        current_tick,
                        trigger_tick,
                    );
                    self.pending = Some(request);
                    self.push_audit(
                        current_tick,
                        source_song_id,
                        target_song_id,
                        Some(trigger_tick),
                        Some(quantize_mode),
                        JumpAuditKind::Replaced,
                    );
                    return Ok(JumpQueueOutcome::Replaced {
                        previous: existing,
                        current: request,
                    });
                }
                JumpReentryPolicy::KeepFirst => {
                    self.push_audit(
                        current_tick,
                        source_song_id,
                        target_song_id,
                        Some(existing.trigger_tick),
                        Some(quantize_mode),
                        JumpAuditKind::IgnoredKeepFirst,
                    );
                    return Ok(JumpQueueOutcome::KeptExisting(existing));
                }
                JumpReentryPolicy::RejectBusy => {
                    self.push_audit(
                        current_tick,
                        source_song_id,
                        target_song_id,
                        Some(existing.trigger_tick),
                        Some(quantize_mode),
                        JumpAuditKind::RejectedBusy,
                    );
                    return Err(JumpSpecError::TransitionAlreadyPending {
                        existing_target_song_id: existing.target_song_id,
                        trigger_tick: existing.trigger_tick,
                    });
                }
            }
        }

        let request = self.allocate_request(
            source_song_id,
            target_song_id,
            target_entry_tick,
            quantize_mode,
            current_tick,
            trigger_tick,
        );
        self.pending = Some(request);
        self.push_audit(
            current_tick,
            source_song_id,
            target_song_id,
            Some(trigger_tick),
            Some(quantize_mode),
            JumpAuditKind::Armed,
        );
        Ok(JumpQueueOutcome::Armed(request))
    }

    pub fn cancel_pending_jump(
        &mut self,
        current_tick: u64,
    ) -> Result<PendingJumpRequest, JumpSpecError> {
        let Some(cancelled) = self.pending.take() else {
            return Err(JumpSpecError::NoPendingTransition);
        };
        self.push_audit(
            current_tick,
            cancelled.source_song_id,
            cancelled.target_song_id,
            Some(cancelled.trigger_tick),
            Some(cancelled.quantize_mode),
            JumpAuditKind::Cancelled,
        );
        Ok(cancelled)
    }

    pub fn poll_transition(
        &mut self,
        current_tick: u64,
    ) -> Result<Option<ExecutedTransition>, JumpSpecError> {
        self.last_polled_tick = current_tick;
        let Some(pending) = self.pending else {
            return Ok(None);
        };
        if current_tick < pending.trigger_tick {
            return Ok(None);
        }

        let Some(target_song) = self.songs.get(&pending.target_song_id) else {
            self.pending = None;
            return Err(JumpSpecError::UnknownSong {
                song_id: pending.target_song_id,
            });
        };
        let state = target_song.preload_state;
        if state != SongPreloadState::Ready {
            self.pending = None;
            self.push_audit(
                current_tick,
                pending.source_song_id,
                pending.target_song_id,
                Some(pending.trigger_tick),
                Some(pending.quantize_mode),
                JumpAuditKind::BlockedNotReady,
            );
            return Err(JumpSpecError::TargetSongNotReady {
                song_id: pending.target_song_id,
                state,
            });
        }

        self.pending = None;
        self.active_song_id = pending.target_song_id;
        self.last_polled_tick = pending.target_entry_tick;
        self.push_audit(
            current_tick,
            pending.source_song_id,
            pending.target_song_id,
            Some(pending.trigger_tick),
            Some(pending.quantize_mode),
            JumpAuditKind::Executed,
        );
        Ok(Some(ExecutedTransition {
            request_id: pending.request_id,
            from_song_id: pending.source_song_id,
            to_song_id: pending.target_song_id,
            target_entry_tick: pending.target_entry_tick,
            quantize_mode: pending.quantize_mode,
            scheduled_trigger_tick: pending.trigger_tick,
            executed_at_tick: current_tick,
        }))
    }

    fn allocate_request(
        &mut self,
        source_song_id: u32,
        target_song_id: u32,
        target_entry_tick: u64,
        quantize_mode: JumpQuantizeMode,
        requested_at_tick: u64,
        trigger_tick: u64,
    ) -> PendingJumpRequest {
        let request_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        PendingJumpRequest {
            request_id,
            source_song_id,
            target_song_id,
            target_entry_tick,
            quantize_mode,
            requested_at_tick,
            trigger_tick,
        }
    }

    fn push_audit(
        &mut self,
        tick: u64,
        source_song_id: u32,
        target_song_id: u32,
        trigger_tick: Option<u64>,
        quantize_mode: Option<JumpQuantizeMode>,
        kind: JumpAuditKind,
    ) {
        if self.audit_events.len() == self.audit_capacity {
            let _ = self.audit_events.pop_front();
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_events.push_back(JumpAuditEvent {
            seq,
            tick,
            source_song_id,
            target_song_id,
            trigger_tick,
            quantize_mode,
            kind,
        });
    }
}

#[cfg(test)]
mod tests;
