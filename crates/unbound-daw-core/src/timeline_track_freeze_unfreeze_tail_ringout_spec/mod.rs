use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FreezeSnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezeState {
    Active,
    Frozen,
    PartiallyFrozen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackMutationOp {
    EditClip,
    ToggleMute,
    ToggleRecordArm,
    ModifyInsertChain,
    DeleteTrack,
}

impl TrackMutationOp {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EditClip => "编辑音频或 MIDI 片段",
            Self::ToggleMute => "切换原轨静音状态",
            Self::ToggleRecordArm => "切换录音预备状态",
            Self::ModifyInsertChain => "修改插入效果器链",
            Self::DeleteTrack => "删除冻结轨道",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    InvalidConfig(String),
    TrackNotFound(u64),
    TrackAlreadyFrozen(u64),
    TrackNotFrozen(u64),
    SnapshotMismatch {
        track_id: u64,
        wanted: u64,
        actual: u64,
    },
    SnapshotChecksumFailed {
        track_id: u64,
        wanted: u64,
        actual: u64,
    },
    TrackLocked {
        track_id: u64,
        op_label: &'static str,
    },
    FrameRangeOverflow,
    DuplicateTrack(u64),
    InvalidAudioPeak,
    EmptyTrackContent(u64),
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(reason) => write!(f, "尾音侦测配置无效：{}", reason),
            Self::TrackNotFound(id) => write!(f, "未找到轨道 {}", id),
            Self::TrackAlreadyFrozen(id) => write!(f, "轨道 {} 当前已处于冻结状态", id),
            Self::TrackNotFrozen(id) => write!(f, "轨道 {} 当前未处于冻结状态", id),
            Self::SnapshotMismatch {
                track_id,
                wanted,
                actual,
            } => write!(
                f,
                "轨道 {} 快照编号不匹配：期望 {}，实际 {}",
                track_id, wanted, actual
            ),
            Self::SnapshotChecksumFailed {
                track_id,
                wanted,
                actual,
            } => write!(
                f,
                "轨道 {} 解冻快照校验失败：期望 {:#018x}，实际 {:#018x}",
                track_id, wanted, actual
            ),
            Self::TrackLocked { track_id, op_label } => {
                write!(
                    f,
                    "轨道 {} 已冻结锁定，禁止执行操作：{}",
                    track_id, op_label
                )
            }
            Self::FrameRangeOverflow => write!(f, "冻结尾音帧范围计算发生溢出"),
            Self::DuplicateTrack(id) => write!(f, "轨道 {} 已存在，禁止重复注册", id),
            Self::InvalidAudioPeak => write!(f, "音频块峰值无效，必须为非负有限数值"),
            Self::EmptyTrackContent(id) => write!(f, "轨道 {} 内容长度为 0 帧，无法执行冻结", id),
        }
    }
}

impl Error for FreezeSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailDetectionConfig {
    pub sample_rate_hz: u32,
    pub silence_threshold_db_milli: i32,
    pub min_silence_frames: u64,
    pub max_tail_frames: u64,
    pub safety_pad_frames: u64,
    pub block_size_frames: u32,
}

impl TailDetectionConfig {
    pub fn standard_reverb(sample_rate_hz: u32) -> Self {
        let sr = u64::from(sample_rate_hz.max(1));
        Self {
            sample_rate_hz,
            silence_threshold_db_milli: -60_000,
            min_silence_frames: sr / 4,
            max_tail_frames: sr.saturating_mul(12),
            safety_pad_frames: sr / 20,
            block_size_frames: 512,
        }
    }

    pub fn validate(&self) -> Result<(), FreezeSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(FreezeSpecError::InvalidConfig(
                "采样率必须大于 0".to_string(),
            ));
        }
        if self.block_size_frames == 0 {
            return Err(FreezeSpecError::InvalidConfig(
                "块大小必须大于 0".to_string(),
            ));
        }
        if self.silence_threshold_db_milli > 0 {
            return Err(FreezeSpecError::InvalidConfig(
                "静音阈值（毫分贝）不能大于 0".to_string(),
            ));
        }
        if self.min_silence_frames == 0 {
            return Err(FreezeSpecError::InvalidConfig(
                "连续静音判定帧数必须大于 0".to_string(),
            ));
        }
        if self.max_tail_frames < self.min_silence_frames {
            return Err(FreezeSpecError::InvalidConfig(
                "最大尾音帧数不能小于连续静音判定帧数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailDetectionOutcome {
    SilentImmediate {
        effective_tail_frames: u64,
    },
    DetectedEnd {
        raw_tail_frames: u64,
        padded_tail_frames: u64,
        peak_db_milli: i32,
    },
    TruncatedAtMax {
        clamped_tail_frames: u64,
        last_peak_db_milli: i32,
    },
}

impl TailDetectionOutcome {
    pub fn effective_frames(self) -> u64 {
        match self {
            Self::SilentImmediate {
                effective_tail_frames,
            } => effective_tail_frames,
            Self::DetectedEnd {
                padded_tail_frames, ..
            } => padded_tail_frames,
            Self::TruncatedAtMax {
                clamped_tail_frames,
                ..
            } => clamped_tail_frames,
        }
    }
}

pub fn linear_peak_to_db_milli(peak: f64) -> Result<i32, FreezeSpecError> {
    if !peak.is_finite() || peak < 0.0 {
        return Err(FreezeSpecError::InvalidAudioPeak);
    }
    if peak == 0.0 {
        return Ok(-144_000);
    }
    let db = 20.0 * peak.log10();
    let clamped = db.clamp(-144.0, 24.0);
    Ok((clamped * 1000.0).round() as i32)
}

#[derive(Debug, Clone)]
pub struct TailRingoutDetector {
    config: TailDetectionConfig,
    elapsed_frames: u64,
    consecutive_silence_frames: u64,
    saw_audible_signal: bool,
    max_peak_db_milli: i32,
    last_peak_db_milli: i32,
    completed: Option<TailDetectionOutcome>,
}

impl TailRingoutDetector {
    pub fn new(config: TailDetectionConfig) -> Result<Self, FreezeSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            elapsed_frames: 0,
            consecutive_silence_frames: 0,
            saw_audible_signal: false,
            max_peak_db_milli: -144_000,
            last_peak_db_milli: -144_000,
            completed: None,
        })
    }

    pub fn elapsed_frames(&self) -> u64 {
        self.elapsed_frames
    }

    pub fn process_block_peak(
        &mut self,
        block_frames: u64,
        block_peak_linear: f64,
    ) -> Result<Option<TailDetectionOutcome>, FreezeSpecError> {
        if let Some(done) = self.completed {
            return Ok(Some(done));
        }
        let peak_db = linear_peak_to_db_milli(block_peak_linear)?;
        self.last_peak_db_milli = peak_db;
        if peak_db > self.max_peak_db_milli {
            self.max_peak_db_milli = peak_db;
        }
        self.elapsed_frames = self
            .elapsed_frames
            .checked_add(block_frames)
            .ok_or(FreezeSpecError::FrameRangeOverflow)?;

        if peak_db > self.config.silence_threshold_db_milli {
            self.saw_audible_signal = true;
            self.consecutive_silence_frames = 0;
        } else {
            self.consecutive_silence_frames = self
                .consecutive_silence_frames
                .checked_add(block_frames)
                .ok_or(FreezeSpecError::FrameRangeOverflow)?;
        }

        if self.consecutive_silence_frames >= self.config.min_silence_frames {
            let outcome = if !self.saw_audible_signal {
                TailDetectionOutcome::SilentImmediate {
                    effective_tail_frames: 0,
                }
            } else {
                let raw = self
                    .elapsed_frames
                    .saturating_sub(self.consecutive_silence_frames);
                let padded = raw
                    .saturating_add(self.config.safety_pad_frames)
                    .min(self.config.max_tail_frames);
                TailDetectionOutcome::DetectedEnd {
                    raw_tail_frames: raw,
                    padded_tail_frames: padded,
                    peak_db_milli: self.max_peak_db_milli,
                }
            };
            self.completed = Some(outcome);
            return Ok(Some(outcome));
        }

        if self.elapsed_frames >= self.config.max_tail_frames {
            let outcome = TailDetectionOutcome::TruncatedAtMax {
                clamped_tail_frames: self.config.max_tail_frames,
                last_peak_db_milli: self.last_peak_db_milli,
            };
            self.completed = Some(outcome);
            return Ok(Some(outcome));
        }

        Ok(None)
    }

    pub fn finish(&self) -> TailDetectionOutcome {
        if let Some(done) = self.completed {
            return done;
        }
        if !self.saw_audible_signal {
            return TailDetectionOutcome::SilentImmediate {
                effective_tail_frames: 0,
            };
        }
        let raw = self
            .elapsed_frames
            .saturating_sub(self.consecutive_silence_frames);
        let padded = raw
            .saturating_add(self.config.safety_pad_frames)
            .min(self.config.max_tail_frames);
        TailDetectionOutcome::DetectedEnd {
            raw_tail_frames: raw,
            padded_tail_frames: padded,
            peak_db_milli: self.max_peak_db_milli,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginalTrackSnapshot {
    pub track_id: TrackId,
    pub snapshot_id: FreezeSnapshotId,
    pub content_end_frame: u64,
    pub tail_frames: u64,
    pub frozen_end_frame: u64,
    pub original_muted: bool,
    pub original_soloed: bool,
    pub original_record_armed: bool,
    pub original_editable: bool,
    pub original_insert_slot_count: usize,
    pub bypassed_insert_indices: BTreeSet<usize>,
    pub tail_outcome: TailDetectionOutcome,
    pub checksum: u64,
}

impl OriginalTrackSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |state: &mut u64, value: u64| {
            for b in value.to_le_bytes() {
                *state ^= u64::from(b);
                *state = state.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix(&mut h, self.track_id.0);
        mix(&mut h, self.snapshot_id.0);
        mix(&mut h, self.content_end_frame);
        mix(&mut h, self.tail_frames);
        mix(&mut h, self.frozen_end_frame);
        mix(&mut h, u64::from(self.original_muted));
        mix(&mut h, u64::from(self.original_soloed));
        mix(&mut h, u64::from(self.original_record_armed));
        mix(&mut h, u64::from(self.original_editable));
        mix(&mut h, self.original_insert_slot_count as u64);
        for idx in &self.bypassed_insert_indices {
            mix(&mut h, *idx as u64);
        }
        mix(&mut h, self.tail_outcome.effective_frames());
        h
    }

    pub fn verify_checksum(&self) -> Result<(), FreezeSpecError> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(FreezeSpecError::SnapshotChecksumFailed {
                track_id: self.track_id.0,
                wanted: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRuntimeState {
    pub track_id: TrackId,
    pub freeze_state: FreezeState,
    pub muted: bool,
    pub soloed: bool,
    pub record_armed: bool,
    pub editable: bool,
    pub lock_reason: Option<String>,
    pub insert_slot_count: usize,
    pub bypassed_insert_indices: BTreeSet<usize>,
    pub frozen_audio_start_frame: Option<u64>,
    pub frozen_audio_end_frame: Option<u64>,
    pub active_snapshot: Option<FreezeSnapshotId>,
}

impl TrackRuntimeState {
    pub fn new_active(track_id: TrackId, insert_slot_count: usize) -> Self {
        Self {
            track_id,
            freeze_state: FreezeState::Active,
            muted: false,
            soloed: false,
            record_armed: false,
            editable: true,
            lock_reason: None,
            insert_slot_count,
            bypassed_insert_indices: BTreeSet::new(),
            frozen_audio_start_frame: None,
            frozen_audio_end_frame: None,
            active_snapshot: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrackFreezeController {
    tracks: BTreeMap<TrackId, TrackRuntimeState>,
    snapshots: BTreeMap<FreezeSnapshotId, OriginalTrackSnapshot>,
    next_snapshot_id: u64,
}

impl TrackFreezeController {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            next_snapshot_id: 1,
        }
    }

    pub fn register_track(&mut self, state: TrackRuntimeState) -> Result<(), FreezeSpecError> {
        let id = state.track_id;
        if self.tracks.contains_key(&id) {
            return Err(FreezeSpecError::DuplicateTrack(id.0));
        }
        self.tracks.insert(id, state);
        Ok(())
    }

    pub fn track_state(&self, track_id: TrackId) -> Result<&TrackRuntimeState, FreezeSpecError> {
        self.tracks
            .get(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id.0))
    }

    pub fn snapshot(&self, snapshot_id: FreezeSnapshotId) -> Option<&OriginalTrackSnapshot> {
        self.snapshots.get(&snapshot_id)
    }

    pub fn freeze_track(
        &mut self,
        track_id: TrackId,
        content_end_frame: u64,
        config: &TailDetectionConfig,
        block_peaks: &[(u64, f64)],
    ) -> Result<OriginalTrackSnapshot, FreezeSpecError> {
        if content_end_frame == 0 {
            return Err(FreezeSpecError::EmptyTrackContent(track_id.0));
        }
        let state = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id.0))?;
        if state.freeze_state != FreezeState::Active {
            return Err(FreezeSpecError::TrackAlreadyFrozen(track_id.0));
        }

        let mut detector = TailRingoutDetector::new(config.clone())?;
        for &(frames, peak) in block_peaks {
            if detector.process_block_peak(frames, peak)?.is_some() {
                break;
            }
        }
        let outcome = detector.finish();
        let tail_frames = outcome.effective_frames();
        let frozen_end_frame = content_end_frame
            .checked_add(tail_frames)
            .ok_or(FreezeSpecError::FrameRangeOverflow)?;

        let snapshot_id = FreezeSnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self
            .next_snapshot_id
            .checked_add(1)
            .ok_or(FreezeSpecError::FrameRangeOverflow)?;

        let mut snap = OriginalTrackSnapshot {
            track_id,
            snapshot_id,
            content_end_frame,
            tail_frames,
            frozen_end_frame,
            original_muted: state.muted,
            original_soloed: state.soloed,
            original_record_armed: state.record_armed,
            original_editable: state.editable,
            original_insert_slot_count: state.insert_slot_count,
            bypassed_insert_indices: state.bypassed_insert_indices.clone(),
            tail_outcome: outcome,
            checksum: 0,
        };
        snap.checksum = snap.compute_checksum();

        let state_mut = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id.0))?;
        state_mut.freeze_state = FreezeState::Frozen;
        state_mut.muted = true;
        state_mut.soloed = false;
        state_mut.record_armed = false;
        state_mut.editable = false;
        state_mut.lock_reason = Some(format!("轨道已冻结（快照 {}）", snapshot_id.0));
        state_mut.bypassed_insert_indices = (0..state_mut.insert_slot_count).collect();
        state_mut.frozen_audio_start_frame = Some(0);
        state_mut.frozen_audio_end_frame = Some(frozen_end_frame);
        state_mut.active_snapshot = Some(snapshot_id);

        self.snapshots.insert(snapshot_id, snap.clone());
        Ok(snap)
    }

    pub fn check_mutation_allowed(
        &self,
        track_id: TrackId,
        op: TrackMutationOp,
    ) -> Result<(), FreezeSpecError> {
        let state = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id.0))?;
        if state.freeze_state == FreezeState::Frozen
            || state.freeze_state == FreezeState::PartiallyFrozen
        {
            return Err(FreezeSpecError::TrackLocked {
                track_id: track_id.0,
                op_label: op.label_zh(),
            });
        }
        Ok(())
    }

    pub fn unfreeze_track(
        &mut self,
        track_id: TrackId,
    ) -> Result<OriginalTrackSnapshot, FreezeSpecError> {
        let active_snap_id = {
            let state = self
                .tracks
                .get(&track_id)
                .ok_or(FreezeSpecError::TrackNotFound(track_id.0))?;
            if state.freeze_state == FreezeState::Active {
                return Err(FreezeSpecError::TrackNotFrozen(track_id.0));
            }
            state
                .active_snapshot
                .ok_or(FreezeSpecError::TrackNotFrozen(track_id.0))?
        };

        let snap =
            self.snapshots
                .get(&active_snap_id)
                .ok_or(FreezeSpecError::SnapshotMismatch {
                    track_id: track_id.0,
                    wanted: active_snap_id.0,
                    actual: 0,
                })?;
        if snap.track_id != track_id {
            return Err(FreezeSpecError::SnapshotMismatch {
                track_id: track_id.0,
                wanted: track_id.0,
                actual: snap.track_id.0,
            });
        }
        snap.verify_checksum()?;
        let restored = snap.clone();

        let state_mut = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id.0))?;
        state_mut.freeze_state = FreezeState::Active;
        state_mut.muted = restored.original_muted;
        state_mut.soloed = restored.original_soloed;
        state_mut.record_armed = restored.original_record_armed;
        state_mut.editable = restored.original_editable;
        state_mut.lock_reason = None;
        state_mut.insert_slot_count = restored.original_insert_slot_count;
        state_mut.bypassed_insert_indices = restored.bypassed_insert_indices.clone();
        state_mut.frozen_audio_start_frame = None;
        state_mut.frozen_audio_end_frame = None;
        state_mut.active_snapshot = None;

        self.snapshots.remove(&active_snap_id);
        Ok(restored)
    }

    pub fn frozen_track_ids(&self) -> BTreeSet<TrackId> {
        self.tracks
            .iter()
            .filter(|(_, state)| state.freeze_state != FreezeState::Active)
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn total_frozen_tail_frames(&self) -> u64 {
        self.snapshots
            .values()
            .fold(0u64, |acc, s| acc.saturating_add(s.tail_frames))
    }
}

#[cfg(test)]
mod tests;
