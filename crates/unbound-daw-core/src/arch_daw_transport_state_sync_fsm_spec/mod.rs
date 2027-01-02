use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const MAX_AUDIT_ENTRIES_DEFAULT: usize = 256;
const MIN_LOOP_LENGTH_SAMPLES: u64 = 64;
const MAX_CROSSFADE_SAMPLES: u32 = 48000;
const MAX_MULTI_WRAP_SEGMENTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportState {
    Stopped,
    PreRoll,
    Playing,
    Recording,
    PunchIn,
    Paused,
    Locating,
}

impl TransportState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::PreRoll => "预卷中",
            Self::Playing => "播放中",
            Self::Recording => "录音中",
            Self::PunchIn => "插录中",
            Self::Paused => "已暂停",
            Self::Locating => "定位中",
        }
    }

    pub fn is_rolling(self) -> bool {
        matches!(
            self,
            Self::PreRoll | Self::Playing | Self::Recording | Self::PunchIn
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportTrigger {
    Play,
    Stop,
    Pause,
    Resume,
    StartPreRoll,
    CompletePreRoll,
    Record,
    EnterPunchIn,
    ExitPunchIn,
    BeginLocate,
    CompleteLocate,
}

impl TransportTrigger {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Play => "播放",
            Self::Stop => "停止",
            Self::Pause => "暂停",
            Self::Resume => "继续",
            Self::StartPreRoll => "启动预卷",
            Self::CompletePreRoll => "完成预卷",
            Self::Record => "开始录音",
            Self::EnterPunchIn => "进入插录",
            Self::ExitPunchIn => "退出插录",
            Self::BeginLocate => "开始定位",
            Self::CompleteLocate => "完成定位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreRollTarget {
    Playing,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegion {
    pub start_sample: u64,
    pub end_sample: u64,
    pub enabled: bool,
    pub boundary_crossfade_samples: u32,
}

impl LoopRegion {
    pub fn disabled() -> Self {
        Self {
            start_sample: 0,
            end_sample: 0,
            enabled: false,
            boundary_crossfade_samples: 0,
        }
    }

    pub fn validate(&self) -> Result<(), TransportError> {
        if !self.enabled {
            return Ok(());
        }
        if self.end_sample <= self.start_sample {
            return Err(TransportError::InvalidLoopRegion {
                start_sample: self.start_sample,
                end_sample: self.end_sample,
            });
        }
        let span = self.end_sample - self.start_sample;
        if span < MIN_LOOP_LENGTH_SAMPLES {
            return Err(TransportError::LoopTooShort {
                actual_samples: span,
                min_samples: MIN_LOOP_LENGTH_SAMPLES,
            });
        }
        if self.boundary_crossfade_samples > MAX_CROSSFADE_SAMPLES {
            return Err(TransportError::InvalidCrossfadeLength {
                requested_samples: self.boundary_crossfade_samples,
                max_samples: MAX_CROSSFADE_SAMPLES,
            });
        }
        if u64::from(self.boundary_crossfade_samples) > span / 2 {
            return Err(TransportError::CrossfadeExceedsLoopHalf {
                crossfade_samples: self.boundary_crossfade_samples,
                loop_length_samples: span,
            });
        }
        Ok(())
    }

    pub fn length_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRegion {
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub enabled: bool,
}

impl PunchRegion {
    pub fn disabled() -> Self {
        Self {
            punch_in_sample: 0,
            punch_out_sample: 0,
            enabled: false,
        }
    }

    pub fn validate(&self) -> Result<(), TransportError> {
        if !self.enabled {
            return Ok(());
        }
        if self.punch_out_sample <= self.punch_in_sample {
            return Err(TransportError::InvalidPunchRegion {
                punch_in_sample: self.punch_in_sample,
                punch_out_sample: self.punch_out_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeWindow {
    pub old_start_sample: u64,
    pub new_start_sample: u64,
    pub total_samples: u32,
    pub remaining_samples: u32,
    pub curve: CrossfadeCurve,
}

impl CrossfadeWindow {
    pub fn new(
        old_start_sample: u64,
        new_start_sample: u64,
        total_samples: u32,
        curve: CrossfadeCurve,
    ) -> Result<Self, TransportError> {
        if total_samples == 0 || total_samples > MAX_CROSSFADE_SAMPLES {
            return Err(TransportError::InvalidCrossfadeLength {
                requested_samples: total_samples,
                max_samples: MAX_CROSSFADE_SAMPLES,
            });
        }
        Ok(Self {
            old_start_sample,
            new_start_sample,
            total_samples,
            remaining_samples: total_samples,
            curve,
        })
    }

    pub fn gains_at_offset(&self, offset: u32) -> (f64, f64) {
        if self.total_samples == 0 {
            return (0.0, 1.0);
        }
        let clamped = offset.min(self.total_samples);
        let progress = f64::from(clamped) / f64::from(self.total_samples);
        match self.curve {
            CrossfadeCurve::Linear => (1.0 - progress, progress),
            CrossfadeCurve::EqualPower => {
                let angle = progress * std::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            CrossfadeCurve::SCurve => {
                let smooth = progress * progress * (3.0 - 2.0 * progress);
                (1.0 - smooth, smooth)
            }
        }
    }

    pub fn advance(&mut self, frames: u32) -> u32 {
        let consumed = frames.min(self.remaining_samples);
        self.remaining_samples -= consumed;
        consumed
    }

    pub fn is_finished(&self) -> bool {
        self.remaining_samples == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExternalClockSource {
    Internal,
    MidiClock,
    MtcSmpte,
    WordClock,
    AbletonLink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockLockState {
    FreeRunning,
    Acquiring,
    Locked,
    DriftWarning,
    Holdover,
    Lost,
}

impl ClockLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRunning => "内部自由运行",
            Self::Acquiring => "锁相捕获中",
            Self::Locked => "已稳定锁定",
            Self::DriftWarning => "频偏预警",
            Self::Holdover => "保持惯性同步",
            Self::Lost => "外部时钟失锁",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExternalClockConfig {
    pub source: ExternalClockSource,
    pub slave_mode_enforced: bool,
    pub max_phase_tolerance_samples: u32,
    pub max_drift_ppm: f64,
    pub lock_threshold_ticks: u32,
    pub max_holdover_ticks: u32,
}

impl ExternalClockConfig {
    pub fn internal_default() -> Self {
        Self {
            source: ExternalClockSource::Internal,
            slave_mode_enforced: false,
            max_phase_tolerance_samples: 8,
            max_drift_ppm: 50.0,
            lock_threshold_ticks: 4,
            max_holdover_ticks: 8,
        }
    }

    pub fn validate(&self) -> Result<(), TransportError> {
        if self.lock_threshold_ticks == 0 || self.max_holdover_ticks == 0 {
            return Err(TransportError::InvalidClockConfig);
        }
        if !self.max_drift_ppm.is_finite() || self.max_drift_ppm <= 0.0 {
            return Err(TransportError::InvalidClockConfig);
        }
        if self.source == ExternalClockSource::Internal && self.slave_mode_enforced {
            return Err(TransportError::InternalClockCannotEnforceSlave);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExternalClockSync {
    pub config: ExternalClockConfig,
    pub lock_state: ClockLockState,
    pub last_phase_error_samples: i64,
    pub last_drift_ppm: f64,
    pub consecutive_good_ticks: u32,
    pub holdover_ticks: u32,
}

impl ExternalClockSync {
    pub fn new(config: ExternalClockConfig) -> Result<Self, TransportError> {
        config.validate()?;
        let lock_state = if config.source == ExternalClockSource::Internal {
            ClockLockState::FreeRunning
        } else {
            ClockLockState::Acquiring
        };
        Ok(Self {
            config,
            lock_state,
            last_phase_error_samples: 0,
            last_drift_ppm: 0.0,
            consecutive_good_ticks: 0,
            holdover_ticks: 0,
        })
    }

    pub fn ingest_pulse(
        &mut self,
        phase_error_samples: i64,
        drift_ppm: f64,
    ) -> Result<ClockLockState, TransportError> {
        if !drift_ppm.is_finite() {
            return Err(TransportError::InvalidClockMeasurement);
        }
        if self.config.source == ExternalClockSource::Internal {
            self.last_phase_error_samples = 0;
            self.last_drift_ppm = 0.0;
            self.lock_state = ClockLockState::FreeRunning;
            return Ok(self.lock_state);
        }
        self.last_phase_error_samples = phase_error_samples;
        self.last_drift_ppm = drift_ppm;
        let phase_ok = phase_error_samples.unsigned_abs()
            <= u64::from(self.config.max_phase_tolerance_samples);
        let drift_abs = drift_ppm.abs();
        let drift_ok = drift_abs <= self.config.max_drift_ppm;
        let drift_severe = drift_abs > self.config.max_drift_ppm * 2.0;

        if phase_ok && drift_ok {
            self.holdover_ticks = 0;
            self.consecutive_good_ticks = self.consecutive_good_ticks.saturating_add(1);
            if self.consecutive_good_ticks >= self.config.lock_threshold_ticks {
                self.lock_state = ClockLockState::Locked;
            } else if self.lock_state != ClockLockState::Locked {
                self.lock_state = ClockLockState::Acquiring;
            }
        } else if !drift_severe && self.lock_state == ClockLockState::Locked {
            self.consecutive_good_ticks = 0;
            self.lock_state = ClockLockState::DriftWarning;
        } else {
            self.consecutive_good_ticks = 0;
            self.holdover_ticks = self.holdover_ticks.saturating_add(1);
            if self.holdover_ticks >= self.config.max_holdover_ticks {
                self.lock_state = ClockLockState::Lost;
            } else {
                self.lock_state = ClockLockState::Holdover;
            }
        }
        Ok(self.lock_state)
    }

    pub fn ingest_missing_pulse(&mut self) -> ClockLockState {
        if self.config.source == ExternalClockSource::Internal {
            self.lock_state = ClockLockState::FreeRunning;
            return self.lock_state;
        }
        self.consecutive_good_ticks = 0;
        self.holdover_ticks = self.holdover_ticks.saturating_add(1);
        if self.holdover_ticks >= self.config.max_holdover_ticks {
            self.lock_state = ClockLockState::Lost;
        } else {
            self.lock_state = ClockLockState::Holdover;
        }
        self.lock_state
    }

    pub fn blocks_manual_transport_override(&self) -> bool {
        self.config.slave_mode_enforced
            && matches!(
                self.lock_state,
                ClockLockState::Acquiring | ClockLockState::Locked | ClockLockState::DriftWarning
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditCategory {
    StateTransition,
    SnapshotPublished,
    AudioAcknowledged,
    TransactionCommitted,
    TransactionRolledBack,
    LoopWrapped,
    CrossfadeStarted,
    ClockLockChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq_id: u64,
    pub generation: u64,
    pub category: AuditCategory,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct TransportAuditLog {
    entries: BTreeMap<u64, AuditEntry>,
    category_counts: BTreeMap<AuditCategory, u64>,
    next_seq_id: u64,
    max_entries: usize,
}

impl TransportAuditLog {
    pub fn new(max_entries: usize) -> Self {
        let effective_max = if max_entries == 0 {
            MAX_AUDIT_ENTRIES_DEFAULT
        } else {
            max_entries
        };
        Self {
            entries: BTreeMap::new(),
            category_counts: BTreeMap::new(),
            next_seq_id: 1,
            max_entries: effective_max,
        }
    }

    pub fn record(&mut self, generation: u64, category: AuditCategory, summary_zh: String) -> u64 {
        let seq_id = self.next_seq_id;
        self.next_seq_id = self.next_seq_id.saturating_add(1);
        self.entries.insert(
            seq_id,
            AuditEntry {
                seq_id,
                generation,
                category,
                summary_zh,
            },
        );
        let counter = self.category_counts.entry(category).or_insert(0);
        *counter = counter.saturating_add(1);
        while self.entries.len() > self.max_entries {
            if let Some((&oldest_key, _)) = self.entries.iter().next() {
                self.entries.remove(&oldest_key);
            } else {
                break;
            }
        }
        seq_id
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn category_count(&self, category: AuditCategory) -> u64 {
        match self.category_counts.get(&category) {
            Some(&count) => count,
            None => 0,
        }
    }

    pub fn entries_by_category(&self, category: AuditCategory) -> Vec<AuditEntry> {
        self.entries
            .values()
            .filter(|entry| entry.category == category)
            .cloned()
            .collect()
    }

    pub fn entries_since_generation(&self, min_generation: u64) -> Vec<AuditEntry> {
        self.entries
            .values()
            .filter(|entry| entry.generation >= min_generation)
            .cloned()
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransportError {
    IllegalTransition {
        from: TransportState,
        trigger: TransportTrigger,
    },
    RecordArmRequired,
    PreRollNotConfigured,
    PunchRegionNotEnabled,
    InvalidLoopRegion {
        start_sample: u64,
        end_sample: u64,
    },
    LoopTooShort {
        actual_samples: u64,
        min_samples: u64,
    },
    InvalidPunchRegion {
        punch_in_sample: u64,
        punch_out_sample: u64,
    },
    InvalidCrossfadeLength {
        requested_samples: u32,
        max_samples: u32,
    },
    CrossfadeExceedsLoopHalf {
        crossfade_samples: u32,
        loop_length_samples: u64,
    },
    GenerationConflict {
        expected: u64,
        actual: u64,
    },
    EmptyTransactionBatch,
    ExternalClockSlaveLocked {
        lock_state: ClockLockState,
    },
    InvalidClockConfig,
    InternalClockCannotEnforceSlave,
    InvalidClockMeasurement,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    BlockWrapLimitExceeded {
        max_segments: usize,
    },
    BatchCommandFailed {
        command_index: usize,
        reason: Box<TransportError>,
    },
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IllegalTransition { from, trigger } => write!(
                f,
                "非法传输状态跃迁：当前状态为「{}」，不允许执行「{}」操作",
                from.label_zh(),
                trigger.label_zh()
            ),
            Self::RecordArmRequired => write!(f, "未启用音轨录音预备状态，禁止进入录音或插录模式"),
            Self::PreRollNotConfigured => write!(f, "预卷长度必须大于零样本方可启动预卷"),
            Self::PunchRegionNotEnabled => write!(f, "未启用有效插录区间，无法进入插录状态"),
            Self::InvalidLoopRegion {
                start_sample,
                end_sample,
            } => write!(
                f,
                "循环区间无效：结束样本位置（{}）必须大于起始样本位置（{}）",
                end_sample, start_sample
            ),
            Self::LoopTooShort {
                actual_samples,
                min_samples,
            } => write!(
                f,
                "循环区间过短：当前为 {} 样本，最小允许 {} 样本",
                actual_samples, min_samples
            ),
            Self::InvalidPunchRegion {
                punch_in_sample,
                punch_out_sample,
            } => write!(
                f,
                "插录区间无效：退出样本位置（{}）必须大于进入样本位置（{}）",
                punch_out_sample, punch_in_sample
            ),
            Self::InvalidCrossfadeLength {
                requested_samples,
                max_samples,
            } => write!(
                f,
                "交叉淡变窗口长度无效：请求 {} 样本，有效范围为 1 至 {} 样本",
                requested_samples, max_samples
            ),
            Self::CrossfadeExceedsLoopHalf {
                crossfade_samples,
                loop_length_samples,
            } => write!(
                f,
                "循环边界交叉淡变长度（{} 样本）不得超过循环总长度（{} 样本）的一半",
                crossfade_samples, loop_length_samples
            ),
            Self::GenerationConflict { expected, actual } => write!(
                f,
                "事务提交世代号冲突：预期世代号 {}，当前实际世代号 {}，已触发原子回滚",
                expected, actual
            ),
            Self::EmptyTransactionBatch => write!(f, "批处理事务命令列表为空，拒绝提交"),
            Self::ExternalClockSlaveLocked { lock_state } => write!(
                f,
                "外部时钟从属锁定生效中（当前状态：{}），禁止本地手动篡改传输位置或启停状态",
                lock_state.label_zh()
            ),
            Self::InvalidClockConfig => write!(f, "外部时钟同步参数配置无效"),
            Self::InternalClockCannotEnforceSlave => {
                write!(f, "内部时钟源不支持强制从属锁定模式")
            }
            Self::InvalidClockMeasurement => write!(f, "外部时钟频偏测量值非法，必须为有限数值"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率配置无效：{} 赫兹超出合理音频范围", sample_rate_hz)
            }
            Self::BlockWrapLimitExceeded { max_segments } => write!(
                f,
                "单次音频块循环回绕分段数超过上限（{} 段），已中断调度以保护实时线程",
                max_segments
            ),
            Self::BatchCommandFailed {
                command_index,
                reason,
            } => write!(
                f,
                "批处理事务第 {} 条命令校验失败，已完整回滚：{}",
                command_index + 1,
                reason
            ),
        }
    }
}

impl std::error::Error for TransportError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportSnapshot {
    pub generation: u64,
    pub state: TransportState,
    pub resume_state_after_locate: TransportState,
    pub sample_position: u64,
    pub sample_rate_hz: u32,
    pub record_armed: bool,
    pub pre_roll_samples: u64,
    pub pre_roll_remaining_samples: u64,
    pub pre_roll_target: PreRollTarget,
    pub loop_region: LoopRegion,
    pub punch_region: PunchRegion,
    pub active_crossfade: Option<CrossfadeWindow>,
    pub clock_lock_state: ClockLockState,
    pub external_slave_enforced: bool,
}

impl TransportSnapshot {
    pub fn initial(sample_rate_hz: u32) -> Result<Self, TransportError> {
        if !(8000..=384000).contains(&sample_rate_hz) {
            return Err(TransportError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            generation: 1,
            state: TransportState::Stopped,
            resume_state_after_locate: TransportState::Stopped,
            sample_position: 0,
            sample_rate_hz,
            record_armed: false,
            pre_roll_samples: 0,
            pre_roll_remaining_samples: 0,
            pre_roll_target: PreRollTarget::Playing,
            loop_region: LoopRegion::disabled(),
            punch_region: PunchRegion::disabled(),
            active_crossfade: None,
            clock_lock_state: ClockLockState::FreeRunning,
            external_slave_enforced: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSyncObservation {
    pub snapshot_generation: u64,
    pub updated: bool,
    pub coalesced_generations: u64,
}

pub struct LockFreeTransportBridge {
    slots: [std::sync::Mutex<TransportSnapshot>; 2],
    active_slot: AtomicUsize,
    published_generation: AtomicU64,
    audio_ack_generation: AtomicU64,
}

impl LockFreeTransportBridge {
    pub fn new(initial: TransportSnapshot) -> Self {
        let initial_generation = initial.generation;
        Self {
            slots: [
                std::sync::Mutex::new(initial),
                std::sync::Mutex::new(initial),
            ],
            active_slot: AtomicUsize::new(0),
            published_generation: AtomicU64::new(initial_generation),
            audio_ack_generation: AtomicU64::new(initial_generation),
        }
    }

    pub fn publish_from_ui(&self, snapshot: TransportSnapshot) -> u64 {
        let current_active = self.active_slot.load(Ordering::Acquire);
        let back_slot = 1 - current_active;
        if let Ok(mut guard) = self.slots[back_slot].lock() {
            *guard = snapshot;
        }
        self.active_slot.store(back_slot, Ordering::Release);
        self.published_generation
            .store(snapshot.generation, Ordering::Release);
        snapshot.generation
    }

    pub fn poll_from_audio(
        &self,
        last_seen_generation: &mut u64,
    ) -> (TransportSnapshot, AudioSyncObservation) {
        let active = self.active_slot.load(Ordering::Acquire);
        let snapshot = match self.slots[active].lock() {
            Ok(guard) => *guard,
            Err(poisoned) => *poisoned.into_inner(),
        };
        let updated = snapshot.generation > *last_seen_generation;
        let coalesced_generations = if snapshot.generation > last_seen_generation.saturating_add(1)
        {
            snapshot.generation - *last_seen_generation - 1
        } else {
            0
        };
        if updated {
            *last_seen_generation = snapshot.generation;
            self.audio_ack_generation
                .store(snapshot.generation, Ordering::Release);
        }
        (
            snapshot,
            AudioSyncObservation {
                snapshot_generation: snapshot.generation,
                updated,
                coalesced_generations,
            },
        )
    }

    pub fn published_generation(&self) -> u64 {
        self.published_generation.load(Ordering::Acquire)
    }

    pub fn audio_acknowledged_generation(&self) -> u64 {
        self.audio_ack_generation.load(Ordering::Acquire)
    }

    pub fn has_pending_audio_sync(&self) -> bool {
        self.published_generation() > self.audio_acknowledged_generation()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSegment {
    pub state: TransportState,
    pub buffer_offset: u32,
    pub frame_count: u32,
    pub start_sample: u64,
    pub end_sample: u64,
    pub crossfade_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopWrapEvent {
    pub buffer_offset: u32,
    pub wrapped_from_sample: u64,
    pub wrapped_to_sample: u64,
    pub crossfade_triggered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBlockSchedule {
    pub segments: Vec<BlockSegment>,
    pub loop_wraps: Vec<LoopWrapEvent>,
    pub final_state: TransportState,
    pub final_sample_position: u64,
    pub remaining_pre_roll_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BatchCommand {
    Trigger(TransportTrigger),
    SeekTo {
        target_sample: u64,
        crossfade_samples: u32,
        curve: CrossfadeCurve,
    },
    ConfigureLoop(LoopRegion),
    ConfigurePreRoll {
        pre_roll_samples: u64,
        target: PreRollTarget,
    },
    ConfigurePunch(PunchRegion),
    SetRecordArmed(bool),
    SetExternalClock(ExternalClockConfig),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportTransactionBatch {
    pub batch_id: u64,
    pub expected_generation: u64,
    pub commands: Vec<BatchCommand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionCommitReceipt {
    pub batch_id: u64,
    pub previous_generation: u64,
    pub committed_generation: u64,
    pub applied_commands: usize,
}

#[derive(Debug, Clone)]
struct EngineCoreState {
    snapshot: TransportSnapshot,
    clock_sync: ExternalClockSync,
}

pub struct TransportStateSyncEngine {
    core: EngineCoreState,
    transition_table: BTreeMap<(TransportState, TransportTrigger), TransportState>,
    bridge: LockFreeTransportBridge,
    audit_log: TransportAuditLog,
}

impl TransportStateSyncEngine {
    pub fn new(sample_rate_hz: u32, audit_capacity: usize) -> Result<Self, TransportError> {
        let snapshot = TransportSnapshot::initial(sample_rate_hz)?;
        let clock_sync = ExternalClockSync::new(ExternalClockConfig::internal_default())?;
        let transition_table = build_transition_table();
        let bridge = LockFreeTransportBridge::new(snapshot);
        let audit_log = TransportAuditLog::new(audit_capacity);
        Ok(Self {
            core: EngineCoreState {
                snapshot,
                clock_sync,
            },
            transition_table,
            bridge,
            audit_log,
        })
    }

    pub fn snapshot(&self) -> TransportSnapshot {
        self.core.snapshot
    }

    pub fn clock_sync(&self) -> ExternalClockSync {
        self.core.clock_sync
    }

    pub fn bridge(&self) -> &LockFreeTransportBridge {
        &self.bridge
    }

    pub fn audit_log(&self) -> &TransportAuditLog {
        &self.audit_log
    }

    pub fn legal_triggers_for(&self, state: TransportState) -> BTreeSet<TransportTrigger> {
        self.transition_table
            .keys()
            .filter_map(|&(from, trigger)| if from == state { Some(trigger) } else { None })
            .collect()
    }

    pub fn can_transition(&self, from: TransportState, trigger: TransportTrigger) -> bool {
        self.transition_table.contains_key(&(from, trigger))
    }

    pub fn apply_trigger(&mut self, trigger: TransportTrigger) -> Result<u64, TransportError> {
        let mut staged = self.core.clone();
        apply_trigger_on_core(&mut staged, &self.transition_table, trigger)?;
        let prev_state = self.core.snapshot.state;
        let next_state = staged.snapshot.state;
        let new_generation = self.commit_staged_core(staged);
        self.audit_log.record(
            new_generation,
            AuditCategory::StateTransition,
            format!(
                "传输状态由「{}」经「{}」跃迁至「{}」",
                prev_state.label_zh(),
                trigger.label_zh(),
                next_state.label_zh()
            ),
        );
        Ok(new_generation)
    }

    pub fn seek_with_crossfade(
        &mut self,
        target_sample: u64,
        crossfade_samples: u32,
        curve: CrossfadeCurve,
    ) -> Result<u64, TransportError> {
        let mut staged = self.core.clone();
        apply_seek_on_core(&mut staged, target_sample, crossfade_samples, curve)?;
        let has_crossfade = staged.snapshot.active_crossfade.is_some();
        let new_generation = self.commit_staged_core(staged);
        if has_crossfade {
            self.audit_log.record(
                new_generation,
                AuditCategory::CrossfadeStarted,
                format!(
                    "无缝定位至样本 {} 并启动 {} 样本交叉淡变窗口",
                    target_sample, crossfade_samples
                ),
            );
        }
        Ok(new_generation)
    }

    pub fn execute_transaction_batch(
        &mut self,
        batch: &TransportTransactionBatch,
    ) -> Result<TransactionCommitReceipt, TransportError> {
        if batch.commands.is_empty() {
            return Err(TransportError::EmptyTransactionBatch);
        }
        let actual_generation = self.core.snapshot.generation;
        if batch.expected_generation != actual_generation {
            let err = TransportError::GenerationConflict {
                expected: batch.expected_generation,
                actual: actual_generation,
            };
            self.audit_log.record(
                actual_generation,
                AuditCategory::TransactionRolledBack,
                format!("批处理事务 #{} 世代号冲突已回滚：{}", batch.batch_id, err),
            );
            return Err(err);
        }

        let mut staged = self.core.clone();
        for (idx, cmd) in batch.commands.iter().enumerate() {
            let step_result = apply_batch_command_on_core(&mut staged, &self.transition_table, cmd);
            if let Err(reason) = step_result {
                let wrapped = TransportError::BatchCommandFailed {
                    command_index: idx,
                    reason: Box::new(reason),
                };
                self.audit_log.record(
                    actual_generation,
                    AuditCategory::TransactionRolledBack,
                    format!(
                        "批处理事务 #{} 执行失败已原子回滚：{}",
                        batch.batch_id, wrapped
                    ),
                );
                return Err(wrapped);
            }
        }

        let committed_generation = self.commit_staged_core(staged);
        self.audit_log.record(
            committed_generation,
            AuditCategory::TransactionCommitted,
            format!(
                "批处理事务 #{} 原子提交成功，共应用 {} 条命令",
                batch.batch_id,
                batch.commands.len()
            ),
        );
        Ok(TransactionCommitReceipt {
            batch_id: batch.batch_id,
            previous_generation: actual_generation,
            committed_generation,
            applied_commands: batch.commands.len(),
        })
    }

    pub fn ingest_external_clock_pulse(
        &mut self,
        phase_error_samples: i64,
        drift_ppm: f64,
    ) -> Result<ClockLockState, TransportError> {
        let prev_lock = self.core.clock_sync.lock_state;
        let next_lock = self
            .core
            .clock_sync
            .ingest_pulse(phase_error_samples, drift_ppm)?;
        self.core.snapshot.clock_lock_state = next_lock;
        if next_lock != prev_lock {
            let new_generation = self.bump_and_publish();
            self.audit_log.record(
                new_generation,
                AuditCategory::ClockLockChanged,
                format!(
                    "外部时钟锁相状态由「{}」变更为「{}」",
                    prev_lock.label_zh(),
                    next_lock.label_zh()
                ),
            );
        }
        Ok(next_lock)
    }

    pub fn ingest_missing_external_clock_pulse(&mut self) -> ClockLockState {
        let prev_lock = self.core.clock_sync.lock_state;
        let next_lock = self.core.clock_sync.ingest_missing_pulse();
        self.core.snapshot.clock_lock_state = next_lock;
        if next_lock != prev_lock {
            let new_generation = self.bump_and_publish();
            self.audit_log.record(
                new_generation,
                AuditCategory::ClockLockChanged,
                format!(
                    "外部时钟脉冲缺失，锁相状态由「{}」降级为「{}」",
                    prev_lock.label_zh(),
                    next_lock.label_zh()
                ),
            );
        }
        next_lock
    }

    pub fn poll_audio_thread(
        &mut self,
        last_seen_generation: &mut u64,
    ) -> (TransportSnapshot, AudioSyncObservation) {
        let (snap, obs) = self.bridge.poll_from_audio(last_seen_generation);
        if obs.updated {
            self.audit_log.record(
                snap.generation,
                AuditCategory::AudioAcknowledged,
                format!(
                    "音频回调线程确认快照世代号 {}（合并跳过 {} 代）",
                    snap.generation, obs.coalesced_generations
                ),
            );
        }
        (snap, obs)
    }

    pub fn advance_audio_block(
        &mut self,
        block_frames: u32,
    ) -> Result<AudioBlockSchedule, TransportError> {
        let mut segments = Vec::new();
        let mut loop_wraps = Vec::new();
        let mut remaining = block_frames;
        let mut buffer_offset = 0u32;

        if !self.core.snapshot.state.is_rolling() || block_frames == 0 {
            return Ok(AudioBlockSchedule {
                segments,
                loop_wraps,
                final_state: self.core.snapshot.state,
                final_sample_position: self.core.snapshot.sample_position,
                remaining_pre_roll_samples: self.core.snapshot.pre_roll_remaining_samples,
            });
        }

        let mut iterations = 0usize;
        while remaining > 0 {
            iterations += 1;
            if iterations > MAX_MULTI_WRAP_SEGMENTS {
                return Err(TransportError::BlockWrapLimitExceeded {
                    max_segments: MAX_MULTI_WRAP_SEGMENTS,
                });
            }

            if self.core.snapshot.state == TransportState::PreRoll {
                let pre_rem = self.core.snapshot.pre_roll_remaining_samples;
                let step_u64 = pre_rem.min(u64::from(remaining));
                let step = step_u64 as u32;
                let seg_start = self.core.snapshot.sample_position;
                self.core.snapshot.pre_roll_remaining_samples = pre_rem.saturating_sub(step_u64);
                let crossfade_active = advance_active_crossfade(&mut self.core.snapshot, step);
                segments.push(BlockSegment {
                    state: TransportState::PreRoll,
                    buffer_offset,
                    frame_count: step,
                    start_sample: seg_start,
                    end_sample: seg_start,
                    crossfade_active,
                });
                buffer_offset += step;
                remaining -= step;
                if self.core.snapshot.pre_roll_remaining_samples == 0 {
                    self.core.snapshot.state = match self.core.snapshot.pre_roll_target {
                        PreRollTarget::Playing => TransportState::Playing,
                        PreRollTarget::Recording => {
                            if self.core.snapshot.record_armed {
                                TransportState::Recording
                            } else {
                                TransportState::Playing
                            }
                        }
                    };
                }
                continue;
            }

            if self.core.snapshot.punch_region.enabled && self.core.snapshot.record_armed {
                let pos = self.core.snapshot.sample_position;
                if self.core.snapshot.state == TransportState::Playing
                    && pos == self.core.snapshot.punch_region.punch_in_sample
                {
                    self.core.snapshot.state = TransportState::PunchIn;
                } else if self.core.snapshot.state == TransportState::PunchIn
                    && pos >= self.core.snapshot.punch_region.punch_out_sample
                {
                    self.core.snapshot.state = TransportState::Playing;
                }
            }

            let current_pos = self.core.snapshot.sample_position;
            let mut max_step = u64::from(remaining);

            let loop_active = self.core.snapshot.loop_region.enabled
                && current_pos < self.core.snapshot.loop_region.end_sample;
            if loop_active {
                let dist_to_loop_end = self.core.snapshot.loop_region.end_sample - current_pos;
                max_step = max_step.min(dist_to_loop_end);
            }

            if self.core.snapshot.punch_region.enabled && self.core.snapshot.record_armed {
                if self.core.snapshot.state == TransportState::Playing
                    && current_pos < self.core.snapshot.punch_region.punch_in_sample
                {
                    let dist_to_punch_in =
                        self.core.snapshot.punch_region.punch_in_sample - current_pos;
                    max_step = max_step.min(dist_to_punch_in);
                } else if self.core.snapshot.state == TransportState::PunchIn
                    && current_pos < self.core.snapshot.punch_region.punch_out_sample
                {
                    let dist_to_punch_out =
                        self.core.snapshot.punch_region.punch_out_sample - current_pos;
                    max_step = max_step.min(dist_to_punch_out);
                }
            }

            let step = max_step as u32;
            let next_pos = current_pos.saturating_add(u64::from(step));
            let crossfade_active = advance_active_crossfade(&mut self.core.snapshot, step);
            segments.push(BlockSegment {
                state: self.core.snapshot.state,
                buffer_offset,
                frame_count: step,
                start_sample: current_pos,
                end_sample: next_pos,
                crossfade_active,
            });
            self.core.snapshot.sample_position = next_pos;
            buffer_offset += step;
            remaining -= step;

            if self.core.snapshot.punch_region.enabled && self.core.snapshot.record_armed {
                if self.core.snapshot.state == TransportState::Playing
                    && self.core.snapshot.sample_position
                        == self.core.snapshot.punch_region.punch_in_sample
                {
                    self.core.snapshot.state = TransportState::PunchIn;
                } else if self.core.snapshot.state == TransportState::PunchIn
                    && self.core.snapshot.sample_position
                        == self.core.snapshot.punch_region.punch_out_sample
                {
                    self.core.snapshot.state = TransportState::Playing;
                }
            }

            if self.core.snapshot.loop_region.enabled
                && self.core.snapshot.sample_position == self.core.snapshot.loop_region.end_sample
            {
                let wrap_from = self.core.snapshot.sample_position;
                let wrap_to = self.core.snapshot.loop_region.start_sample;
                self.core.snapshot.sample_position = wrap_to;
                let xfade_len = self.core.snapshot.loop_region.boundary_crossfade_samples;
                let mut xfade_triggered = false;
                if xfade_len > 0 {
                    if let Ok(window) = CrossfadeWindow::new(
                        wrap_from,
                        wrap_to,
                        xfade_len,
                        CrossfadeCurve::EqualPower,
                    ) {
                        self.core.snapshot.active_crossfade = Some(window);
                        xfade_triggered = true;
                    }
                }
                loop_wraps.push(LoopWrapEvent {
                    buffer_offset,
                    wrapped_from_sample: wrap_from,
                    wrapped_to_sample: wrap_to,
                    crossfade_triggered: xfade_triggered,
                });
                self.audit_log.record(
                    self.core.snapshot.generation,
                    AuditCategory::LoopWrapped,
                    format!("循环边界样本级回绕：从 {} 回绕至 {}", wrap_from, wrap_to),
                );
            }
        }

        Ok(AudioBlockSchedule {
            segments,
            loop_wraps,
            final_state: self.core.snapshot.state,
            final_sample_position: self.core.snapshot.sample_position,
            remaining_pre_roll_samples: self.core.snapshot.pre_roll_remaining_samples,
        })
    }

    fn commit_staged_core(&mut self, mut staged: EngineCoreState) -> u64 {
        let next_generation = self.core.snapshot.generation.saturating_add(1);
        staged.snapshot.generation = next_generation;
        staged.snapshot.clock_lock_state = staged.clock_sync.lock_state;
        staged.snapshot.external_slave_enforced = staged.clock_sync.config.slave_mode_enforced;
        self.core = staged;
        self.bridge.publish_from_ui(self.core.snapshot);
        self.audit_log.record(
            next_generation,
            AuditCategory::SnapshotPublished,
            format!("双缓冲快照已发布至世代号 {}", next_generation),
        );
        next_generation
    }

    fn bump_and_publish(&mut self) -> u64 {
        let next_generation = self.core.snapshot.generation.saturating_add(1);
        self.core.snapshot.generation = next_generation;
        self.bridge.publish_from_ui(self.core.snapshot);
        self.audit_log.record(
            next_generation,
            AuditCategory::SnapshotPublished,
            format!("双缓冲快照已发布至世代号 {}", next_generation),
        );
        next_generation
    }
}

fn advance_active_crossfade(snapshot: &mut TransportSnapshot, frames: u32) -> bool {
    if let Some(mut window) = snapshot.active_crossfade {
        window.advance(frames);
        if window.is_finished() {
            snapshot.active_crossfade = None;
        } else {
            snapshot.active_crossfade = Some(window);
        }
        true
    } else {
        false
    }
}

fn apply_trigger_on_core(
    core: &mut EngineCoreState,
    table: &BTreeMap<(TransportState, TransportTrigger), TransportState>,
    trigger: TransportTrigger,
) -> Result<(), TransportError> {
    if core.clock_sync.blocks_manual_transport_override()
        && matches!(
            trigger,
            TransportTrigger::Play
                | TransportTrigger::Stop
                | TransportTrigger::Pause
                | TransportTrigger::Resume
                | TransportTrigger::BeginLocate
        )
    {
        return Err(TransportError::ExternalClockSlaveLocked {
            lock_state: core.clock_sync.lock_state,
        });
    }

    let current = core.snapshot.state;
    let Some(&planned_next) = table.get(&(current, trigger)) else {
        return Err(TransportError::IllegalTransition {
            from: current,
            trigger,
        });
    };

    match trigger {
        TransportTrigger::Record => {
            if !core.snapshot.record_armed {
                return Err(TransportError::RecordArmRequired);
            }
            core.snapshot.state = planned_next;
        }
        TransportTrigger::EnterPunchIn => {
            if !core.snapshot.record_armed {
                return Err(TransportError::RecordArmRequired);
            }
            if !core.snapshot.punch_region.enabled {
                return Err(TransportError::PunchRegionNotEnabled);
            }
            core.snapshot.state = planned_next;
        }
        TransportTrigger::StartPreRoll => {
            if core.snapshot.pre_roll_samples == 0 {
                return Err(TransportError::PreRollNotConfigured);
            }
            if core.snapshot.pre_roll_target == PreRollTarget::Recording
                && !core.snapshot.record_armed
            {
                return Err(TransportError::RecordArmRequired);
            }
            core.snapshot.pre_roll_remaining_samples = core.snapshot.pre_roll_samples;
            core.snapshot.state = TransportState::PreRoll;
        }
        TransportTrigger::CompletePreRoll => {
            core.snapshot.pre_roll_remaining_samples = 0;
            core.snapshot.state = match core.snapshot.pre_roll_target {
                PreRollTarget::Playing => TransportState::Playing,
                PreRollTarget::Recording => {
                    if !core.snapshot.record_armed {
                        return Err(TransportError::RecordArmRequired);
                    }
                    TransportState::Recording
                }
            };
        }
        TransportTrigger::BeginLocate => {
            core.snapshot.resume_state_after_locate = match current {
                TransportState::Recording | TransportState::PunchIn => TransportState::Playing,
                other => other,
            };
            core.snapshot.state = TransportState::Locating;
        }
        TransportTrigger::CompleteLocate => {
            core.snapshot.state = core.snapshot.resume_state_after_locate;
        }
        TransportTrigger::Stop => {
            core.snapshot.pre_roll_remaining_samples = 0;
            core.snapshot.active_crossfade = None;
            core.snapshot.state = TransportState::Stopped;
        }
        _ => {
            core.snapshot.state = planned_next;
        }
    }

    Ok(())
}

fn apply_seek_on_core(
    core: &mut EngineCoreState,
    target_sample: u64,
    crossfade_samples: u32,
    curve: CrossfadeCurve,
) -> Result<(), TransportError> {
    if core.clock_sync.blocks_manual_transport_override() {
        return Err(TransportError::ExternalClockSlaveLocked {
            lock_state: core.clock_sync.lock_state,
        });
    }
    let old_sample = core.snapshot.sample_position;
    if crossfade_samples > 0 {
        let window = CrossfadeWindow::new(old_sample, target_sample, crossfade_samples, curve)?;
        if core.snapshot.state.is_rolling() {
            core.snapshot.active_crossfade = Some(window);
        }
    } else {
        core.snapshot.active_crossfade = None;
    }
    core.snapshot.sample_position = target_sample;
    Ok(())
}

fn apply_batch_command_on_core(
    core: &mut EngineCoreState,
    table: &BTreeMap<(TransportState, TransportTrigger), TransportState>,
    command: &BatchCommand,
) -> Result<(), TransportError> {
    match command {
        BatchCommand::Trigger(trigger) => apply_trigger_on_core(core, table, *trigger),
        BatchCommand::SeekTo {
            target_sample,
            crossfade_samples,
            curve,
        } => apply_seek_on_core(core, *target_sample, *crossfade_samples, *curve),
        BatchCommand::ConfigureLoop(region) => {
            region.validate()?;
            core.snapshot.loop_region = *region;
            Ok(())
        }
        BatchCommand::ConfigurePreRoll {
            pre_roll_samples,
            target,
        } => {
            core.snapshot.pre_roll_samples = *pre_roll_samples;
            core.snapshot.pre_roll_target = *target;
            Ok(())
        }
        BatchCommand::ConfigurePunch(punch) => {
            punch.validate()?;
            core.snapshot.punch_region = *punch;
            Ok(())
        }
        BatchCommand::SetRecordArmed(armed) => {
            core.snapshot.record_armed = *armed;
            Ok(())
        }
        BatchCommand::SetExternalClock(config) => {
            let sync = ExternalClockSync::new(*config)?;
            core.clock_sync = sync;
            core.snapshot.clock_lock_state = sync.lock_state;
            core.snapshot.external_slave_enforced = config.slave_mode_enforced;
            Ok(())
        }
    }
}

fn build_transition_table() -> BTreeMap<(TransportState, TransportTrigger), TransportState> {
    let mut table = BTreeMap::new();

    table.insert(
        (TransportState::Stopped, TransportTrigger::Play),
        TransportState::Playing,
    );
    table.insert(
        (TransportState::Stopped, TransportTrigger::StartPreRoll),
        TransportState::PreRoll,
    );
    table.insert(
        (TransportState::Stopped, TransportTrigger::Record),
        TransportState::Recording,
    );
    table.insert(
        (TransportState::Stopped, TransportTrigger::BeginLocate),
        TransportState::Locating,
    );

    table.insert(
        (TransportState::PreRoll, TransportTrigger::CompletePreRoll),
        TransportState::Playing,
    );
    table.insert(
        (TransportState::PreRoll, TransportTrigger::Stop),
        TransportState::Stopped,
    );
    table.insert(
        (TransportState::PreRoll, TransportTrigger::Pause),
        TransportState::Paused,
    );

    table.insert(
        (TransportState::Playing, TransportTrigger::Stop),
        TransportState::Stopped,
    );
    table.insert(
        (TransportState::Playing, TransportTrigger::Pause),
        TransportState::Paused,
    );
    table.insert(
        (TransportState::Playing, TransportTrigger::Record),
        TransportState::Recording,
    );
    table.insert(
        (TransportState::Playing, TransportTrigger::EnterPunchIn),
        TransportState::PunchIn,
    );
    table.insert(
        (TransportState::Playing, TransportTrigger::BeginLocate),
        TransportState::Locating,
    );

    table.insert(
        (TransportState::Recording, TransportTrigger::Stop),
        TransportState::Stopped,
    );
    table.insert(
        (TransportState::Recording, TransportTrigger::Pause),
        TransportState::Paused,
    );
    table.insert(
        (TransportState::Recording, TransportTrigger::Play),
        TransportState::Playing,
    );
    table.insert(
        (TransportState::Recording, TransportTrigger::BeginLocate),
        TransportState::Locating,
    );

    table.insert(
        (TransportState::PunchIn, TransportTrigger::ExitPunchIn),
        TransportState::Playing,
    );
    table.insert(
        (TransportState::PunchIn, TransportTrigger::Stop),
        TransportState::Stopped,
    );
    table.insert(
        (TransportState::PunchIn, TransportTrigger::BeginLocate),
        TransportState::Locating,
    );

    table.insert(
        (TransportState::Paused, TransportTrigger::Resume),
        TransportState::Playing,
    );
    table.insert(
        (TransportState::Paused, TransportTrigger::Play),
        TransportState::Playing,
    );
    table.insert(
        (TransportState::Paused, TransportTrigger::Stop),
        TransportState::Stopped,
    );
    table.insert(
        (TransportState::Paused, TransportTrigger::Record),
        TransportState::Recording,
    );
    table.insert(
        (TransportState::Paused, TransportTrigger::BeginLocate),
        TransportState::Locating,
    );

    table.insert(
        (TransportState::Locating, TransportTrigger::CompleteLocate),
        TransportState::Stopped,
    );
    table.insert(
        (TransportState::Locating, TransportTrigger::Stop),
        TransportState::Stopped,
    );

    table
}

#[cfg(test)]
mod tests;
