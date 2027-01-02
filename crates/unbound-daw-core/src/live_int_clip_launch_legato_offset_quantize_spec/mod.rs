use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    None,
    EighthNote,
    QuarterNote,
    HalfNote,
    OneBar,
    TwoBars,
    FourBars,
    EightBars,
}

impl LaunchQuantization {
    pub fn ticks(self, grid: MusicalGrid) -> Result<u64, ClipLaunchError> {
        let beat_ticks = grid.ticks_per_beat()?;
        let bar_ticks = grid.ticks_per_bar()?;
        match self {
            LaunchQuantization::None => Ok(0),
            LaunchQuantization::EighthNote => {
                let half = beat_ticks / 2;
                Ok(if half == 0 { 1 } else { half })
            }
            LaunchQuantization::QuarterNote => Ok(beat_ticks),
            LaunchQuantization::HalfNote => beat_ticks
                .checked_mul(2)
                .ok_or(ClipLaunchError::ArithmeticOverflow("半音符量化步长溢出")),
            LaunchQuantization::OneBar => Ok(bar_ticks),
            LaunchQuantization::TwoBars => bar_ticks
                .checked_mul(2)
                .ok_or(ClipLaunchError::ArithmeticOverflow("两小节量化步长溢出")),
            LaunchQuantization::FourBars => bar_ticks
                .checked_mul(4)
                .ok_or(ClipLaunchError::ArithmeticOverflow("四小节量化步长溢出")),
            LaunchQuantization::EightBars => bar_ticks
                .checked_mul(8)
                .ok_or(ClipLaunchError::ArithmeticOverflow("八小节量化步长溢出")),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            LaunchQuantization::None => "立即触发",
            LaunchQuantization::EighthNote => "八分音符",
            LaunchQuantization::QuarterNote => "四分音符",
            LaunchQuantization::HalfNote => "二分音符",
            LaunchQuantization::OneBar => "一小节",
            LaunchQuantization::TwoBars => "两小节",
            LaunchQuantization::FourBars => "四小节",
            LaunchQuantization::EightBars => "八小节",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipLaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegatoAnchorMode {
    Disabled,
    FromTrackPlayhead,
    FromGlobalTransport,
    FromRelativeBarPhase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipPlayState {
    Stopped,
    Queued,
    Playing,
    Stopping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchEventKind {
    Queued,
    Started,
    LegatoHandoff,
    Stopped,
    Cancelled,
    Replaced,
    StopAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueOverflowPolicy {
    ReplaceOldest,
    ReplaceSameTrack,
    RejectNew,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipLaunchError {
    InvalidPpq(u32),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidClipLength {
        clip_id: u64,
        length_ticks: u64,
    },
    InvalidLoopBounds {
        clip_id: u64,
        loop_start: u64,
        loop_end: u64,
        length_ticks: u64,
    },
    InvalidStartMarker {
        clip_id: u64,
        start_marker: u64,
        length_ticks: u64,
    },
    InvalidQueueCapacity(usize),
    InvalidFadeSamples(u32),
    DuplicateClipId(u64),
    UnknownClipId(u64),
    UnknownTrackId(u64),
    TransportRegression {
        previous_tick: u64,
        current_tick: u64,
    },
    QueueFull {
        capacity: usize,
    },
    TrackAlreadyQueued {
        track_id: u64,
        existing_clip_id: u64,
    },
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for ClipLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClipLaunchError::InvalidPpq(ppq) => {
                write!(f, "无效的每四分音符刻度数：{ppq}，必须大于 0")
            }
            ClipLaunchError::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的拍号 {numerator}/{denominator}：分子须大于 0，分母须为 1/2/4/8/16/32"
                )
            }
            ClipLaunchError::InvalidClipLength {
                clip_id,
                length_ticks,
            } => {
                write!(f, "片段 {clip_id} 长度无效：{length_ticks}，必须大于 0")
            }
            ClipLaunchError::InvalidLoopBounds {
                clip_id,
                loop_start,
                loop_end,
                length_ticks,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 循环区间越界：[{loop_start}, {loop_end})，片段总长为 {length_ticks}"
                )
            }
            ClipLaunchError::InvalidStartMarker {
                clip_id,
                start_marker,
                length_ticks,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 起始标记越界：{start_marker}，必须小于片段总长 {length_ticks}"
                )
            }
            ClipLaunchError::InvalidQueueCapacity(capacity) => {
                write!(f, "无效的量化等待队列容量：{capacity}，必须大于 0")
            }
            ClipLaunchError::InvalidFadeSamples(samples) => {
                write!(f, "无效的交叉淡变采样数：{samples}，超出允许上限 65536")
            }
            ClipLaunchError::DuplicateClipId(clip_id) => {
                write!(f, "片段编号重复：{clip_id}")
            }
            ClipLaunchError::UnknownClipId(clip_id) => {
                write!(f, "未找到指定片段编号：{clip_id}")
            }
            ClipLaunchError::UnknownTrackId(track_id) => {
                write!(f, "未找到指定轨道编号：{track_id}")
            }
            ClipLaunchError::TransportRegression {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "走带时钟回退：当前位置 {current_tick} 小于上次位置 {previous_tick}"
                )
            }
            ClipLaunchError::QueueFull { capacity } => {
                write!(f, "量化等待队列已满，当前容量上限为 {capacity}")
            }
            ClipLaunchError::TrackAlreadyQueued {
                track_id,
                existing_clip_id,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 已存在等待中的触发请求（片段 {existing_clip_id}）"
                )
            }
            ClipLaunchError::ArithmeticOverflow(label) => {
                write!(f, "时间刻度计算溢出：{label}")
            }
        }
    }
}

impl Error for ClipLaunchError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicalGrid {
    pub ppq: u32,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
}

impl MusicalGrid {
    pub fn new(ppq: u32, beats_per_bar: u8, beat_unit: u8) -> Result<Self, ClipLaunchError> {
        if ppq == 0 {
            return Err(ClipLaunchError::InvalidPpq(ppq));
        }
        if beats_per_bar == 0 || !matches!(beat_unit, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(ClipLaunchError::InvalidTimeSignature {
                numerator: beats_per_bar,
                denominator: beat_unit,
            });
        }
        Ok(Self {
            ppq,
            beats_per_bar,
            beat_unit,
        })
    }

    pub fn ticks_per_beat(self) -> Result<u64, ClipLaunchError> {
        let quarter_ticks = u64::from(self.ppq);
        let scaled = quarter_ticks
            .checked_mul(4)
            .ok_or(ClipLaunchError::ArithmeticOverflow("单拍刻度换算溢出"))?;
        let unit = u64::from(self.beat_unit);
        let ticks = scaled / unit;
        if ticks == 0 {
            return Err(ClipLaunchError::InvalidPpq(self.ppq));
        }
        Ok(ticks)
    }

    pub fn ticks_per_bar(self) -> Result<u64, ClipLaunchError> {
        self.ticks_per_beat()?
            .checked_mul(u64::from(self.beats_per_bar))
            .ok_or(ClipLaunchError::ArithmeticOverflow("小节刻度换算溢出"))
    }

    pub fn next_quantized_tick(
        self,
        current_tick: u64,
        quant: LaunchQuantization,
    ) -> Result<u64, ClipLaunchError> {
        let step = quant.ticks(self)?;
        if step == 0 {
            return Ok(current_tick);
        }
        let remainder = current_tick % step;
        if remainder == 0 {
            Ok(current_tick)
        } else {
            let delta = step - remainder;
            current_tick
                .checked_add(delta)
                .ok_or(ClipLaunchError::ArithmeticOverflow("量化目标时刻计算溢出"))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipSpec {
    pub clip_id: u64,
    pub track_id: u64,
    pub length_ticks: u64,
    pub start_marker_ticks: u64,
    pub loop_start_ticks: u64,
    pub loop_end_ticks: u64,
    pub loop_enabled: bool,
    pub launch_mode: ClipLaunchMode,
    pub legato_enabled: bool,
    pub quantization: Option<LaunchQuantization>,
    pub crossfade_samples: u32,
}

impl ClipSpec {
    pub fn validate(&self) -> Result<(), ClipLaunchError> {
        if self.length_ticks == 0 {
            return Err(ClipLaunchError::InvalidClipLength {
                clip_id: self.clip_id,
                length_ticks: self.length_ticks,
            });
        }
        if self.start_marker_ticks >= self.length_ticks {
            return Err(ClipLaunchError::InvalidStartMarker {
                clip_id: self.clip_id,
                start_marker: self.start_marker_ticks,
                length_ticks: self.length_ticks,
            });
        }
        if self.loop_enabled
            && (self.loop_start_ticks >= self.loop_end_ticks
                || self.loop_end_ticks > self.length_ticks)
        {
            return Err(ClipLaunchError::InvalidLoopBounds {
                clip_id: self.clip_id,
                loop_start: self.loop_start_ticks,
                loop_end: self.loop_end_ticks,
                length_ticks: self.length_ticks,
            });
        }
        if self.crossfade_samples > 65_536 {
            return Err(ClipLaunchError::InvalidFadeSamples(self.crossfade_samples));
        }
        Ok(())
    }

    pub fn loop_length_ticks(&self) -> u64 {
        if self.loop_enabled && self.loop_end_ticks > self.loop_start_ticks {
            self.loop_end_ticks - self.loop_start_ticks
        } else {
            self.length_ticks
        }
    }

    pub fn wrap_position(&self, absolute_offset_ticks: u64) -> Option<(u64, bool)> {
        if !self.loop_enabled {
            if absolute_offset_ticks < self.length_ticks {
                return Some((absolute_offset_ticks, false));
            }
            return None;
        }
        let loop_len = self.loop_end_ticks - self.loop_start_ticks;
        if absolute_offset_ticks < self.loop_end_ticks {
            Some((absolute_offset_ticks, false))
        } else {
            let past = absolute_offset_ticks - self.loop_start_ticks;
            let wrapped = self.loop_start_ticks + (past % loop_len);
            Some((wrapped, true))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegatoOffsetPlan {
    pub clip_id: u64,
    pub track_id: u64,
    pub anchor_mode: LegatoAnchorMode,
    pub source_reference_tick: u64,
    pub raw_relative_offset_ticks: u64,
    pub resolved_start_offset_ticks: u64,
    pub wrapped_into_loop: bool,
    pub crossfade_samples: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedLaunchEntry {
    pub sequence: u64,
    pub track_id: u64,
    pub clip_id: u64,
    pub enqueued_at_tick: u64,
    pub scheduled_tick: u64,
    pub quantization: LaunchQuantization,
    pub anchor_mode: LegatoAnchorMode,
    pub is_stop_request: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackPlaybackState {
    pub track_id: u64,
    pub active_clip_id: Option<u64>,
    pub clip_playhead_ticks: u64,
    pub clip_started_at_tick: u64,
    pub active_since_sequence: u64,
    pub state: ClipPlayState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchAuditEvent {
    pub sequence: u64,
    pub tick: u64,
    pub track_id: u64,
    pub clip_id: Option<u64>,
    pub kind: LaunchEventKind,
    pub resolved_offset_ticks: Option<u64>,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub grid: MusicalGrid,
    pub global_quantization: LaunchQuantization,
    pub default_anchor_mode: LegatoAnchorMode,
    pub max_queue_entries: usize,
    pub overflow_policy: QueueOverflowPolicy,
    pub preserve_legato_on_stop_cancel: bool,
}

impl SchedulerConfig {
    pub fn validate(&self) -> Result<(), ClipLaunchError> {
        MusicalGrid::new(self.grid.ppq, self.grid.beats_per_bar, self.grid.beat_unit)?;
        if self.max_queue_entries == 0 {
            return Err(ClipLaunchError::InvalidQueueCapacity(
                self.max_queue_entries,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueSummary {
    pub registered_clips: usize,
    pub active_tracks: usize,
    pub queued_entries: usize,
    pub next_scheduled_tick: Option<u64>,
    pub audit_event_count: usize,
}

pub struct ClipLaunchScheduler {
    config: SchedulerConfig,
    current_tick: u64,
    next_sequence: u64,
    clips: BTreeMap<u64, ClipSpec>,
    tracks: BTreeMap<u64, TrackPlaybackState>,
    queue: BTreeMap<u64, QueuedLaunchEntry>,
    track_queue_index: BTreeMap<u64, u64>,
    pending_ticks: BTreeSet<u64>,
    audit_log: Vec<LaunchAuditEvent>,
}

impl ClipLaunchScheduler {
    pub fn new(config: SchedulerConfig) -> Result<Self, ClipLaunchError> {
        config.validate()?;
        Ok(Self {
            config,
            current_tick: 0,
            next_sequence: 1,
            clips: BTreeMap::new(),
            tracks: BTreeMap::new(),
            queue: BTreeMap::new(),
            track_queue_index: BTreeMap::new(),
            pending_ticks: BTreeSet::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn register_clip(&mut self, clip: ClipSpec) -> Result<(), ClipLaunchError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(ClipLaunchError::DuplicateClipId(clip.clip_id));
        }
        let track_id = clip.track_id;
        let clip_id = clip.clip_id;
        self.clips.insert(clip_id, clip);
        self.tracks
            .entry(track_id)
            .or_insert_with(|| TrackPlaybackState {
                track_id,
                active_clip_id: None,
                clip_playhead_ticks: 0,
                clip_started_at_tick: 0,
                active_since_sequence: 0,
                state: ClipPlayState::Stopped,
            });
        Ok(())
    }

    pub fn unregister_clip(&mut self, clip_id: u64) -> Result<ClipSpec, ClipLaunchError> {
        let removed = self
            .clips
            .remove(&clip_id)
            .ok_or(ClipLaunchError::UnknownClipId(clip_id))?;
        if let Some(seq) = self.track_queue_index.get(&removed.track_id).copied() {
            let matches_clip = match self.queue.get(&seq) {
                Some(entry) => !entry.is_stop_request && entry.clip_id == clip_id,
                None => false,
            };
            if matches_clip {
                let _ = self.remove_queue_entry_by_sequence(seq);
            }
        }
        if let Some(track) = self.tracks.get_mut(&removed.track_id)
            && track.active_clip_id == Some(clip_id)
        {
            track.active_clip_id = None;
            track.clip_playhead_ticks = 0;
            track.clip_started_at_tick = 0;
            track.state = ClipPlayState::Stopped;
        }
        Ok(removed)
    }

    pub fn resolve_legato_offset(
        &self,
        clip: &ClipSpec,
        anchor_mode: LegatoAnchorMode,
        scheduled_tick: u64,
    ) -> Result<LegatoOffsetPlan, ClipLaunchError> {
        let effective_mode = if clip.legato_enabled {
            anchor_mode
        } else {
            LegatoAnchorMode::Disabled
        };

        let (source_ref, raw_offset) = match effective_mode {
            LegatoAnchorMode::Disabled => (clip.start_marker_ticks, clip.start_marker_ticks),
            LegatoAnchorMode::FromTrackPlayhead => match self.tracks.get(&clip.track_id) {
                Some(track) if track.active_clip_id.is_some() => {
                    let elapsed = scheduled_tick.saturating_sub(self.current_tick);
                    let projected = track
                        .clip_playhead_ticks
                        .checked_add(elapsed)
                        .ok_or(ClipLaunchError::ArithmeticOverflow("轨道播放头投射溢出"))?;
                    (projected, projected)
                }
                _ => (clip.start_marker_ticks, clip.start_marker_ticks),
            },
            LegatoAnchorMode::FromGlobalTransport => (scheduled_tick, scheduled_tick),
            LegatoAnchorMode::FromRelativeBarPhase => {
                let bar_ticks = self.config.grid.ticks_per_bar()?;
                let phase = scheduled_tick % bar_ticks;
                (phase, phase)
            }
        };

        let (resolved_offset, wrapped) = match effective_mode {
            LegatoAnchorMode::Disabled => (clip.start_marker_ticks, false),
            _ => match clip.wrap_position(raw_offset) {
                Some((pos, did_wrap)) => (pos, did_wrap),
                None => {
                    let wrapped_len = raw_offset % clip.length_ticks;
                    (wrapped_len, true)
                }
            },
        };

        Ok(LegatoOffsetPlan {
            clip_id: clip.clip_id,
            track_id: clip.track_id,
            anchor_mode: effective_mode,
            source_reference_tick: source_ref,
            raw_relative_offset_ticks: raw_offset,
            resolved_start_offset_ticks: resolved_offset,
            wrapped_into_loop: wrapped,
            crossfade_samples: clip.crossfade_samples,
        })
    }

    pub fn request_launch(
        &mut self,
        clip_id: u64,
        anchor_override: Option<LegatoAnchorMode>,
    ) -> Result<QueuedLaunchEntry, ClipLaunchError> {
        let clip = match self.clips.get(&clip_id) {
            Some(c) => c.clone(),
            None => return Err(ClipLaunchError::UnknownClipId(clip_id)),
        };

        let quant = match clip.quantization {
            Some(q) => q,
            None => self.config.global_quantization,
        };
        let scheduled_tick = self
            .config
            .grid
            .next_quantized_tick(self.current_tick, quant)?;
        let anchor_mode = match anchor_override {
            Some(mode) => mode,
            None => self.config.default_anchor_mode,
        };
        let effective_anchor = if clip.legato_enabled {
            anchor_mode
        } else {
            LegatoAnchorMode::Disabled
        };

        self.ensure_queue_slot_for_track(clip.track_id, clip.clip_id)?;

        let sequence = self.allocate_sequence();
        let entry = QueuedLaunchEntry {
            sequence,
            track_id: clip.track_id,
            clip_id: clip.clip_id,
            enqueued_at_tick: self.current_tick,
            scheduled_tick,
            quantization: quant,
            anchor_mode: effective_anchor,
            is_stop_request: false,
        };

        self.queue.insert(sequence, entry.clone());
        self.track_queue_index.insert(clip.track_id, sequence);
        self.pending_ticks.insert(scheduled_tick);

        if let Some(track) = self.tracks.get_mut(&clip.track_id)
            && track.active_clip_id.is_none()
        {
            track.state = ClipPlayState::Queued;
        }

        self.push_audit(
            sequence,
            self.current_tick,
            clip.track_id,
            Some(clip.clip_id),
            LaunchEventKind::Queued,
            None,
            format!(
                "片段 {} 已加入量化队列（{}），计划在刻度 {} 触发",
                clip.clip_id,
                quant.label_zh(),
                scheduled_tick
            ),
        );

        Ok(entry)
    }

    pub fn request_track_stop(
        &mut self,
        track_id: u64,
        quant_override: Option<LaunchQuantization>,
    ) -> Result<QueuedLaunchEntry, ClipLaunchError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(ClipLaunchError::UnknownTrackId(track_id));
        }

        let quant = match quant_override {
            Some(q) => q,
            None => self.config.global_quantization,
        };
        let scheduled_tick = self
            .config
            .grid
            .next_quantized_tick(self.current_tick, quant)?;

        self.ensure_queue_slot_for_track(track_id, 0)?;

        let sequence = self.allocate_sequence();
        let entry = QueuedLaunchEntry {
            sequence,
            track_id,
            clip_id: 0,
            enqueued_at_tick: self.current_tick,
            scheduled_tick,
            quantization: quant,
            anchor_mode: LegatoAnchorMode::Disabled,
            is_stop_request: true,
        };

        self.queue.insert(sequence, entry.clone());
        self.track_queue_index.insert(track_id, sequence);
        self.pending_ticks.insert(scheduled_tick);

        if let Some(track) = self.tracks.get_mut(&track_id)
            && track.active_clip_id.is_some()
        {
            track.state = ClipPlayState::Stopping;
        }

        self.push_audit(
            sequence,
            self.current_tick,
            track_id,
            None,
            LaunchEventKind::Queued,
            None,
            format!(
                "轨道 {track_id} 停止请求已入队（{}），计划在刻度 {scheduled_tick} 执行",
                quant.label_zh()
            ),
        );

        Ok(entry)
    }

    pub fn cancel_track_queue(&mut self, track_id: u64) -> Option<QueuedLaunchEntry> {
        let seq = self.track_queue_index.get(&track_id).copied()?;
        let removed = self.remove_queue_entry_by_sequence(seq)?;
        if let Some(track) = self.tracks.get_mut(&track_id) {
            if track.active_clip_id.is_some() {
                if self.config.preserve_legato_on_stop_cancel || !removed.is_stop_request {
                    track.state = ClipPlayState::Playing;
                }
            } else {
                track.state = ClipPlayState::Stopped;
            }
        }
        let audit_seq = self.allocate_sequence();
        self.push_audit(
            audit_seq,
            self.current_tick,
            track_id,
            if removed.is_stop_request {
                None
            } else {
                Some(removed.clip_id)
            },
            LaunchEventKind::Cancelled,
            None,
            format!("已取消轨道 {track_id} 的待触发请求"),
        );
        Some(removed)
    }

    pub fn cancel_all_queued(&mut self) -> usize {
        let track_ids: Vec<u64> = self.track_queue_index.keys().copied().collect();
        let mut count = 0usize;
        for track_id in track_ids {
            if self.cancel_track_queue(track_id).is_some() {
                count += 1;
            }
        }
        count
    }

    pub fn advance_to(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<LaunchAuditEvent>, ClipLaunchError> {
        if target_tick < self.current_tick {
            return Err(ClipLaunchError::TransportRegression {
                previous_tick: self.current_tick,
                current_tick: target_tick,
            });
        }

        let start_audit_len = self.audit_log.len();
        let due_ticks: Vec<u64> = self.pending_ticks.range(..=target_tick).copied().collect();

        for due_tick in due_ticks {
            let delta = due_tick.saturating_sub(self.current_tick);
            self.advance_active_playheads(delta);
            self.current_tick = due_tick;

            let due_seqs: Vec<u64> = self
                .queue
                .iter()
                .filter(|(_, entry)| entry.scheduled_tick == due_tick)
                .map(|(seq, _)| *seq)
                .collect();

            for seq in due_seqs {
                if let Some(entry) = self.remove_queue_entry_by_sequence(seq) {
                    self.execute_queued_entry(entry)?;
                }
            }
        }

        let final_delta = target_tick.saturating_sub(self.current_tick);
        if final_delta > 0 {
            self.advance_active_playheads(final_delta);
            self.current_tick = target_tick;
        }

        Ok(self.audit_log[start_audit_len..].to_vec())
    }

    pub fn track_state(&self, track_id: u64) -> Option<&TrackPlaybackState> {
        self.tracks.get(&track_id)
    }

    pub fn queued_for_track(&self, track_id: u64) -> Option<&QueuedLaunchEntry> {
        let seq = self.track_queue_index.get(&track_id)?;
        self.queue.get(seq)
    }

    pub fn summary(&self) -> QueueSummary {
        let active_tracks = self
            .tracks
            .values()
            .filter(|track| track.active_clip_id.is_some())
            .count();
        QueueSummary {
            registered_clips: self.clips.len(),
            active_tracks,
            queued_entries: self.queue.len(),
            next_scheduled_tick: self.pending_ticks.first().copied(),
            audit_event_count: self.audit_log.len(),
        }
    }

    pub fn audit_log(&self) -> &[LaunchAuditEvent] {
        &self.audit_log
    }

    pub fn verify_invariants(&self) -> Result<(), ClipLaunchError> {
        if self.queue.len() > self.config.max_queue_entries {
            return Err(ClipLaunchError::QueueFull {
                capacity: self.config.max_queue_entries,
            });
        }
        if self.queue.len() != self.track_queue_index.len() {
            return Err(ClipLaunchError::ArithmeticOverflow(
                "等待队列与轨道索引数量不一致",
            ));
        }
        for (track_id, seq) in &self.track_queue_index {
            match self.queue.get(seq) {
                Some(entry) if entry.track_id == *track_id => {}
                _ => {
                    return Err(ClipLaunchError::UnknownTrackId(*track_id));
                }
            }
        }
        Ok(())
    }

    fn allocate_sequence(&mut self) -> u64 {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        seq
    }

    fn ensure_queue_slot_for_track(
        &mut self,
        track_id: u64,
        incoming_clip_id: u64,
    ) -> Result<(), ClipLaunchError> {
        if let Some(existing_seq) = self.track_queue_index.get(&track_id).copied() {
            match self.config.overflow_policy {
                QueueOverflowPolicy::RejectNew => {
                    let existing_clip_id = match self.queue.get(&existing_seq) {
                        Some(entry) => entry.clip_id,
                        None => 0,
                    };
                    return Err(ClipLaunchError::TrackAlreadyQueued {
                        track_id,
                        existing_clip_id,
                    });
                }
                QueueOverflowPolicy::ReplaceSameTrack | QueueOverflowPolicy::ReplaceOldest => {
                    if let Some(old_entry) = self.remove_queue_entry_by_sequence(existing_seq) {
                        let audit_seq = self.allocate_sequence();
                        self.push_audit(
                            audit_seq,
                            self.current_tick,
                            track_id,
                            if old_entry.is_stop_request {
                                None
                            } else {
                                Some(old_entry.clip_id)
                            },
                            LaunchEventKind::Replaced,
                            None,
                            format!(
                                "轨道 {track_id} 原待触发请求已被新请求（片段 {incoming_clip_id}）替换"
                            ),
                        );
                    }
                }
            }
        }

        if self.queue.len() >= self.config.max_queue_entries {
            match self.config.overflow_policy {
                QueueOverflowPolicy::ReplaceOldest => {
                    if let Some(oldest_seq) = self.queue.keys().next().copied()
                        && let Some(evicted) = self.remove_queue_entry_by_sequence(oldest_seq)
                    {
                        let audit_seq = self.allocate_sequence();
                        self.push_audit(
                            audit_seq,
                            self.current_tick,
                            evicted.track_id,
                            if evicted.is_stop_request {
                                None
                            } else {
                                Some(evicted.clip_id)
                            },
                            LaunchEventKind::Replaced,
                            None,
                            format!(
                                "等待队列达到上限 {}，已淘汰最早请求（序号 {}）",
                                self.config.max_queue_entries, evicted.sequence
                            ),
                        );
                    }
                }
                QueueOverflowPolicy::ReplaceSameTrack | QueueOverflowPolicy::RejectNew => {
                    return Err(ClipLaunchError::QueueFull {
                        capacity: self.config.max_queue_entries,
                    });
                }
            }
        }

        Ok(())
    }

    fn remove_queue_entry_by_sequence(&mut self, seq: u64) -> Option<QueuedLaunchEntry> {
        let removed = self.queue.remove(&seq)?;
        self.track_queue_index.remove(&removed.track_id);
        let tick_still_used = self
            .queue
            .values()
            .any(|entry| entry.scheduled_tick == removed.scheduled_tick);
        if !tick_still_used {
            self.pending_ticks.remove(&removed.scheduled_tick);
        }
        Some(removed)
    }

    fn advance_active_playheads(&mut self, delta: u64) {
        if delta == 0 {
            return;
        }
        let track_ids: Vec<u64> = self.tracks.keys().copied().collect();
        for track_id in track_ids {
            let active_clip_id = match self.tracks.get(&track_id) {
                Some(track) => track.active_clip_id,
                None => None,
            };
            let clip_id = match active_clip_id {
                Some(id) => id,
                None => continue,
            };
            let clip = match self.clips.get(&clip_id) {
                Some(c) => c,
                None => continue,
            };
            let next_pos = match self.tracks.get(&track_id) {
                Some(track) => track.clip_playhead_ticks.saturating_add(delta),
                None => continue,
            };
            match clip.wrap_position(next_pos) {
                Some((wrapped_pos, _)) => {
                    if let Some(track) = self.tracks.get_mut(&track_id) {
                        track.clip_playhead_ticks = wrapped_pos;
                    }
                }
                None => {
                    if let Some(track) = self.tracks.get_mut(&track_id) {
                        track.active_clip_id = None;
                        track.clip_playhead_ticks = 0;
                        track.clip_started_at_tick = 0;
                        track.state = ClipPlayState::Stopped;
                    }
                    let seq = self.allocate_sequence();
                    self.push_audit(
                        seq,
                        self.current_tick.saturating_add(delta),
                        track_id,
                        Some(clip_id),
                        LaunchEventKind::Stopped,
                        None,
                        format!("非循环片段 {clip_id} 已播放完毕并自动停止"),
                    );
                }
            }
        }
    }

    fn execute_queued_entry(&mut self, entry: QueuedLaunchEntry) -> Result<(), ClipLaunchError> {
        if entry.is_stop_request {
            let prev_clip = match self.tracks.get_mut(&entry.track_id) {
                Some(track) => {
                    let old = track.active_clip_id;
                    track.active_clip_id = None;
                    track.clip_playhead_ticks = 0;
                    track.clip_started_at_tick = 0;
                    track.state = ClipPlayState::Stopped;
                    old
                }
                None => return Err(ClipLaunchError::UnknownTrackId(entry.track_id)),
            };
            let audit_seq = self.allocate_sequence();
            self.push_audit(
                audit_seq,
                entry.scheduled_tick,
                entry.track_id,
                prev_clip,
                LaunchEventKind::Stopped,
                None,
                format!(
                    "轨道 {} 已按量化时刻 {} 停止播放",
                    entry.track_id, entry.scheduled_tick
                ),
            );
            return Ok(());
        }

        let clip = match self.clips.get(&entry.clip_id) {
            Some(c) => c.clone(),
            None => return Err(ClipLaunchError::UnknownClipId(entry.clip_id)),
        };

        let plan = self.resolve_legato_offset(&clip, entry.anchor_mode, entry.scheduled_tick)?;
        let had_active = match self.tracks.get(&entry.track_id) {
            Some(track) => track.active_clip_id.is_some(),
            None => false,
        };

        let track = self
            .tracks
            .entry(entry.track_id)
            .or_insert_with(|| TrackPlaybackState {
                track_id: entry.track_id,
                active_clip_id: None,
                clip_playhead_ticks: 0,
                clip_started_at_tick: 0,
                active_since_sequence: 0,
                state: ClipPlayState::Stopped,
            });
        track.active_clip_id = Some(clip.clip_id);
        track.clip_playhead_ticks = plan.resolved_start_offset_ticks;
        track.clip_started_at_tick = entry.scheduled_tick;
        track.active_since_sequence = entry.sequence;
        track.state = ClipPlayState::Playing;

        let kind = if had_active && plan.anchor_mode != LegatoAnchorMode::Disabled {
            LaunchEventKind::LegatoHandoff
        } else {
            LaunchEventKind::Started
        };

        let audit_seq = self.allocate_sequence();
        self.push_audit(
            audit_seq,
            entry.scheduled_tick,
            entry.track_id,
            Some(clip.clip_id),
            kind,
            Some(plan.resolved_start_offset_ticks),
            format!(
                "片段 {} 在刻度 {} 启动，偏移刻度 {}（回绕：{}）",
                clip.clip_id,
                entry.scheduled_tick,
                plan.resolved_start_offset_ticks,
                if plan.wrapped_into_loop { "是" } else { "否" }
            ),
        );
        Ok(())
    }

    fn push_audit(
        &mut self,
        sequence: u64,
        tick: u64,
        track_id: u64,
        clip_id: Option<u64>,
        kind: LaunchEventKind,
        resolved_offset_ticks: Option<u64>,
        detail: String,
    ) {
        self.audit_log.push(LaunchAuditEvent {
            sequence,
            tick,
            track_id,
            clip_id,
            kind,
            resolved_offset_ticks,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
