pub mod runner;

#[cfg(test)]
mod tests;

use core::fmt;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::collections::BTreeSet;

pub use runner::{
    BatchStemRenderWorker, OfflineLufsMeter, OfflineNormalizeProcessor, SanitizeOutcome,
    compute_fade_gain, compute_normalize_gain_plan, db_to_linear, evaluate_fade_curve,
    linear_to_db, sanitize_buffer_in_place, sanitize_sample, sanitize_sample_value,
};

pub const BATCH_STEM_RENDER_WORKER_KEY: &str = "batch_stem_render_worker_v1";
pub const BATCH_STEM_WORKER_SCHEMA_VERSION: u32 = 1;
pub const MAX_BATCH_STEM_SLOTS: usize = 32;
pub const MAX_DEPENDENCIES_PER_TASK: usize = 16;
pub const MAX_TASK_ATTEMPTS: u8 = 10;
pub const MAX_PROGRESS_BPS: u32 = 10_000;
pub const SUPPORTED_SAMPLE_RATES_HZ: [u32; 5] = [44_100, 48_000, 88_200, 96_000, 192_000];

pub const MAX_CHANNELS: usize = 8;
pub const OVERSAMPLE_FACTOR: usize = 4;
pub const OVERSAMPLE_TAPS: usize = 12;

pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

pub const MIN_TARGET_LUFS: f32 = -60.0;
pub const MAX_TARGET_LUFS: f32 = 0.0;
pub const DEFAULT_TARGET_LUFS: f32 = -14.0;

pub const MIN_CEILING_DBTP: f32 = -24.0;
pub const MAX_CEILING_DBTP: f32 = 0.0;
pub const DEFAULT_CEILING_DBTP: f32 = -1.0;

pub const MIN_GAIN_BOOST_DB: f32 = 0.0;
pub const MAX_GAIN_BOOST_DB: f32 = 48.0;
pub const DEFAULT_MAX_GAIN_BOOST_DB: f32 = 18.0;

pub const MIN_GAIN_CUT_DB: f32 = 0.0;
pub const MAX_GAIN_CUT_DB: f32 = 96.0;
pub const DEFAULT_MAX_GAIN_CUT_DB: f32 = 36.0;

pub const MIN_SILENCE_GATE_LUFS: f32 = -120.0;
pub const MAX_SILENCE_GATE_LUFS: f32 = -30.0;
pub const DEFAULT_SILENCE_GATE_LUFS: f32 = -70.0;

pub const MIN_ATTACK_MS: f32 = 0.01;
pub const MAX_ATTACK_MS: f32 = 20.0;
pub const DEFAULT_ATTACK_MS: f32 = 0.5;

pub const MIN_RELEASE_MS: f32 = 1.0;
pub const MAX_RELEASE_MS: f32 = 1_000.0;
pub const DEFAULT_RELEASE_MS: f32 = 50.0;

pub const DEFAULT_BLOCK_FRAMES: usize = 256;
pub const MAX_BLOCK_FRAMES: usize = 65_536;

pub const DENORMAL_FLOOR_F32: f32 = 1.0e-30;
pub const SILENCE_ENERGY_FLOOR_F64: f64 = 1.0e-12;
pub const MIN_LINEAR_DB_FLOOR: f32 = 1.0e-6;
pub const MIN_DB_FLOOR: f32 = -120.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchStemRenderWorkerError {
    EmptyField {
        field: &'static str,
    },
    InvalidTaskId {
        task_id: u64,
    },
    DuplicateTaskId {
        task_id: u64,
    },
    TaskNotFound {
        task_id: u64,
    },
    SlotIndexOutOfBounds {
        slot_index: usize,
        capacity: usize,
    },
    SlotAlreadyOccupied {
        slot_index: usize,
        existing_task_id: u64,
    },
    QueueFull {
        capacity: usize,
    },
    InvalidSampleRate {
        task_id: u64,
        sample_rate_hz: u32,
    },
    InvalidDurationFrames {
        task_id: u64,
    },
    InvalidMaxAttempts {
        task_id: u64,
        max_attempts: u8,
        limit: u8,
    },
    TooManyDependencies {
        task_id: u64,
        found: usize,
        limit: usize,
    },
    SelfDependency {
        task_id: u64,
    },
    DuplicateDependency {
        task_id: u64,
        dependency_id: u64,
    },
    MissingDependency {
        task_id: u64,
        dependency_id: u64,
    },
    CyclicDependency {
        cycle_task_ids: Vec<u64>,
    },
    DependencyNotCompleted {
        task_id: u64,
        dependency_id: u64,
        status: &'static str,
    },
    InvalidStateTransition {
        task_id: u64,
        from: &'static str,
        to: &'static str,
    },
    RetryBudgetExhausted {
        task_id: u64,
        attempts: u8,
        max_attempts: u8,
    },
    InvalidProgressBps {
        task_id: u64,
        progress_bps: u32,
        max_bps: u32,
    },
    SlotIndexMismatch {
        slot_index: usize,
        task_id: u64,
        recorded_slot: usize,
    },
    AttemptCountOutOfRange {
        task_id: u64,
        attempts: u8,
        max_attempts: u8,
    },
    InconsistentTaskState {
        task_id: u64,
        status: &'static str,
        progress_bps: u32,
    },
    TaskHasDependents {
        task_id: u64,
        dependent_id: u64,
    },
    InvalidChannelCount {
        channels: usize,
    },
    InvalidBlockFrames {
        block_frames: usize,
        limit: usize,
    },
    BufferAlignmentMismatch {
        samples: usize,
        channels: usize,
    },
    PlanarChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    PlanarLengthMismatch {
        expected: usize,
        actual: usize,
    },
    RenderSourceFailed {
        task_id: u64,
        attempt: u8,
        detail: String,
    },
    RenderCancelled {
        task_id: u64,
        reason: &'static str,
    },
}

impl fmt::Display for BatchStemRenderWorkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "必填文本字段为空：{field}"),
            Self::InvalidTaskId { task_id } => {
                write!(f, "任务标识必须为正整数，当前为 {task_id}")
            }
            Self::DuplicateTaskId { task_id } => write!(f, "任务标识重复：{task_id}"),
            Self::TaskNotFound { task_id } => write!(f, "任务不存在：{task_id}"),
            Self::SlotIndexOutOfBounds {
                slot_index,
                capacity,
            } => write!(f, "任务槽位索引越界：索引 {slot_index}，容量 {capacity}"),
            Self::SlotAlreadyOccupied {
                slot_index,
                existing_task_id,
            } => write!(f, "任务槽位 {slot_index} 已被任务 {existing_task_id} 占用"),
            Self::QueueFull { capacity } => {
                write!(f, "批量分轨渲染队列已满，最大槽位数为 {capacity}")
            }
            Self::InvalidSampleRate {
                task_id,
                sample_rate_hz,
            } => write!(f, "任务 {task_id} 采样率非法：当前 {sample_rate_hz} 赫兹"),
            Self::InvalidDurationFrames { task_id } => {
                write!(f, "任务 {task_id} 渲染时长帧数必须大于零")
            }
            Self::InvalidMaxAttempts {
                task_id,
                max_attempts,
                limit,
            } => write!(
                f,
                "任务 {task_id} 最大重试次数非法：当前 {max_attempts}，允许范围 1 至 {limit}"
            ),
            Self::TooManyDependencies {
                task_id,
                found,
                limit,
            } => write!(
                f,
                "任务 {task_id} 依赖数量超出上限：当前 {found}，上限 {limit}"
            ),
            Self::SelfDependency { task_id } => write!(f, "任务 {task_id} 不能依赖自身"),
            Self::DuplicateDependency {
                task_id,
                dependency_id,
            } => write!(f, "任务 {task_id} 存在重复依赖：{dependency_id}"),
            Self::MissingDependency {
                task_id,
                dependency_id,
            } => write!(f, "任务 {task_id} 依赖的前置任务 {dependency_id} 不存在"),
            Self::CyclicDependency { cycle_task_ids } => {
                write!(f, "检测到循环依赖，涉及任务：{cycle_task_ids:?}")
            }
            Self::DependencyNotCompleted {
                task_id,
                dependency_id,
                status,
            } => write!(
                f,
                "任务 {task_id} 前置依赖 {dependency_id} 尚未完成，当前状态为 {status}"
            ),
            Self::InvalidStateTransition { task_id, from, to } => {
                write!(f, "任务 {task_id} 无法从当前状态 {from} 切换至 {to}")
            }
            Self::RetryBudgetExhausted {
                task_id,
                attempts,
                max_attempts,
            } => write!(
                f,
                "任务 {task_id} 重试次数已达上限：{attempts}/{max_attempts}"
            ),
            Self::InvalidProgressBps {
                task_id,
                progress_bps,
                max_bps,
            } => write!(
                f,
                "任务 {task_id} 进度值非法：当前 {progress_bps}，允许范围 0 至 {max_bps}"
            ),
            Self::SlotIndexMismatch {
                slot_index,
                task_id,
                recorded_slot,
            } => write!(
                f,
                "槽位索引不一致：槽位 {slot_index} 内记录的任务 {task_id} 槽位为 {recorded_slot}"
            ),
            Self::AttemptCountOutOfRange {
                task_id,
                attempts,
                max_attempts,
            } => write!(
                f,
                "任务 {task_id} 尝试次数 {attempts} 超过最大允许次数 {max_attempts}"
            ),
            Self::InconsistentTaskState {
                task_id,
                status,
                progress_bps,
            } => write!(
                f,
                "任务 {task_id} 状态 {status} 与进度值 {progress_bps} 不一致"
            ),
            Self::TaskHasDependents {
                task_id,
                dependent_id,
            } => write!(
                f,
                "任务 {task_id} 仍被下游任务 {dependent_id} 依赖，无法移除"
            ),
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数超出范围：{channels}（允许 1 至 {MAX_CHANNELS}）")
            }
            Self::InvalidBlockFrames {
                block_frames,
                limit,
            } => write!(f, "分块帧数非法：当前 {block_frames}（允许 1 至 {limit}）"),
            Self::BufferAlignmentMismatch { samples, channels } => {
                write!(f, "交错缓冲区长度 {samples} 无法被声道数 {channels} 整除")
            }
            Self::PlanarChannelCountMismatch { expected, actual } => {
                write!(f, "分轨缓冲声道数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::PlanarLengthMismatch { expected, actual } => {
                write!(f, "分轨缓冲帧数不一致：期望 {expected}，实际 {actual}")
            }
            Self::RenderSourceFailed {
                task_id,
                attempt,
                detail,
            } => write!(f, "任务 {task_id} 第 {attempt} 次渲染失败：{detail}"),
            Self::RenderCancelled { task_id, reason } => {
                write!(f, "任务 {task_id} 渲染已取消：{reason}")
            }
        }
    }
}

impl core::error::Error for BatchStemRenderWorkerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemOutputFormat {
    Wav24,
    Wav32Float,
    Flac24,
    Aiff24,
}

impl StemOutputFormat {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Wav24 => "WAV 24 位",
            Self::Wav32Float => "WAV 32 位浮点",
            Self::Flac24 => "FLAC 24 位",
            Self::Aiff24 => "AIFF 24 位",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Wav24 => 1,
            Self::Wav32Float => 2,
            Self::Flac24 => 3,
            Self::Aiff24 => 4,
        }
    }

    pub const fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Wav24 | Self::Flac24 | Self::Aiff24 => 3,
            Self::Wav32Float => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemPriority {
    Critical = 0,
    High = 1,
    Normal = 2,
    Low = 3,
}

impl StemPriority {
    pub const fn rank(self) -> u8 {
        match self {
            Self::Critical => 0,
            Self::High => 1,
            Self::Normal => 2,
            Self::Low => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemTaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl StemTaskStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "等待中",
            Self::Running => "渲染中",
            Self::Completed => "已完成",
            Self::Failed => "失败",
            Self::Cancelled => "已取消",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Pending => 1,
            Self::Running => 2,
            Self::Completed => 3,
            Self::Failed => 4,
            Self::Cancelled => 5,
        }
    }

    pub const fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Running)
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BatchQueueStatus {
    Empty,
    Idle,
    Running,
    Completed,
    CompletedWithErrors,
    Cancelled,
}

impl BatchQueueStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空队列",
            Self::Idle => "待启动",
            Self::Running => "执行中",
            Self::Completed => "全部完成",
            Self::CompletedWithErrors => "完成但含失败或取消",
            Self::Cancelled => "全部取消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    #[default]
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemNormalizeConfig {
    pub sample_rate_hz: f32,
    pub target_lufs: f32,
    pub true_peak_ceiling_dbtp: f32,
    pub max_gain_boost_db: f32,
    pub max_gain_cut_db: f32,
    pub silence_gate_lufs: f32,
    pub limiter_attack_ms: f32,
    pub limiter_release_ms: f32,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_curve: FadeCurve,
}

impl Default for StemNormalizeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            target_lufs: DEFAULT_TARGET_LUFS,
            true_peak_ceiling_dbtp: DEFAULT_CEILING_DBTP,
            max_gain_boost_db: DEFAULT_MAX_GAIN_BOOST_DB,
            max_gain_cut_db: DEFAULT_MAX_GAIN_CUT_DB,
            silence_gate_lufs: DEFAULT_SILENCE_GATE_LUFS,
            limiter_attack_ms: DEFAULT_ATTACK_MS,
            limiter_release_ms: DEFAULT_RELEASE_MS,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_curve: FadeCurve::SCurve,
        }
    }
}

impl StemNormalizeConfig {
    pub fn sanitized(self) -> Self {
        Self {
            sample_rate_hz: clamp_finite(
                self.sample_rate_hz,
                DEFAULT_SAMPLE_RATE_HZ,
                MIN_SAMPLE_RATE_HZ,
                MAX_SAMPLE_RATE_HZ,
            ),
            target_lufs: clamp_finite(
                self.target_lufs,
                DEFAULT_TARGET_LUFS,
                MIN_TARGET_LUFS,
                MAX_TARGET_LUFS,
            ),
            true_peak_ceiling_dbtp: clamp_finite(
                self.true_peak_ceiling_dbtp,
                DEFAULT_CEILING_DBTP,
                MIN_CEILING_DBTP,
                MAX_CEILING_DBTP,
            ),
            max_gain_boost_db: clamp_finite(
                self.max_gain_boost_db,
                DEFAULT_MAX_GAIN_BOOST_DB,
                MIN_GAIN_BOOST_DB,
                MAX_GAIN_BOOST_DB,
            ),
            max_gain_cut_db: clamp_finite(
                self.max_gain_cut_db,
                DEFAULT_MAX_GAIN_CUT_DB,
                MIN_GAIN_CUT_DB,
                MAX_GAIN_CUT_DB,
            ),
            silence_gate_lufs: clamp_finite(
                self.silence_gate_lufs,
                DEFAULT_SILENCE_GATE_LUFS,
                MIN_SILENCE_GATE_LUFS,
                MAX_SILENCE_GATE_LUFS,
            ),
            limiter_attack_ms: clamp_finite(
                self.limiter_attack_ms,
                DEFAULT_ATTACK_MS,
                MIN_ATTACK_MS,
                MAX_ATTACK_MS,
            ),
            limiter_release_ms: clamp_finite(
                self.limiter_release_ms,
                DEFAULT_RELEASE_MS,
                MIN_RELEASE_MS,
                MAX_RELEASE_MS,
            ),
            fade_in_samples: self.fade_in_samples,
            fade_out_samples: self.fade_out_samples,
            fade_curve: self.fade_curve,
        }
    }
}

#[inline]
fn clamp_finite(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    let v = if value.is_finite() { value } else { fallback };
    let clamped = v.clamp(min, max);
    if clamped == 0.0 { 0.0 } else { clamped }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemRenderJobSpec {
    pub id: u64,
    pub stem_name: String,
    pub output_path: String,
    pub format: StemOutputFormat,
    pub sample_rate_hz: u32,
    pub channels: usize,
    pub duration_frames: u64,
    pub priority: StemPriority,
    pub max_attempts: u8,
    pub dependencies: Vec<u64>,
    pub normalize_config: StemNormalizeConfig,
}

impl StemRenderJobSpec {
    pub fn validate(&self) -> Result<(), BatchStemRenderWorkerError> {
        if self.id == 0 {
            return Err(BatchStemRenderWorkerError::InvalidTaskId { task_id: self.id });
        }
        if self.stem_name.trim().is_empty() {
            return Err(BatchStemRenderWorkerError::EmptyField {
                field: "分轨名称"
            });
        }
        if self.output_path.trim().is_empty() {
            return Err(BatchStemRenderWorkerError::EmptyField {
                field: "输出路径"
            });
        }
        if !SUPPORTED_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(BatchStemRenderWorkerError::InvalidSampleRate {
                task_id: self.id,
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(BatchStemRenderWorkerError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.duration_frames == 0 {
            return Err(BatchStemRenderWorkerError::InvalidDurationFrames { task_id: self.id });
        }
        if self.max_attempts == 0 || self.max_attempts > MAX_TASK_ATTEMPTS {
            return Err(BatchStemRenderWorkerError::InvalidMaxAttempts {
                task_id: self.id,
                max_attempts: self.max_attempts,
                limit: MAX_TASK_ATTEMPTS,
            });
        }
        if self.dependencies.len() > MAX_DEPENDENCIES_PER_TASK {
            return Err(BatchStemRenderWorkerError::TooManyDependencies {
                task_id: self.id,
                found: self.dependencies.len(),
                limit: MAX_DEPENDENCIES_PER_TASK,
            });
        }
        let mut seen = BTreeSet::new();
        for &dep_id in &self.dependencies {
            if dep_id == 0 {
                return Err(BatchStemRenderWorkerError::InvalidTaskId { task_id: dep_id });
            }
            if dep_id == self.id {
                return Err(BatchStemRenderWorkerError::SelfDependency { task_id: self.id });
            }
            if !seen.insert(dep_id) {
                return Err(BatchStemRenderWorkerError::DuplicateDependency {
                    task_id: self.id,
                    dependency_id: dep_id,
                });
            }
        }
        Ok(())
    }

    pub fn normalized(mut self) -> Self {
        self.stem_name = self.stem_name.trim().to_string();
        self.output_path = self.output_path.trim().to_string();
        self.dependencies.sort_unstable();
        self.normalize_config = self.normalize_config.sanitized();
        self.normalize_config.sample_rate_hz = self.sample_rate_hz as f32;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizeGainPlan {
    pub target_lufs: f32,
    pub measured_lufs: f32,
    pub raw_delta_db: f32,
    pub applied_gain_db: f32,
    pub applied_gain_linear: f32,
    pub clamped_high: bool,
    pub clamped_low: bool,
    pub silence_bypassed: bool,
    pub input_non_finite: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfflineNormalizeStats {
    pub frames_processed: u64,
    pub sanitized_samples: u64,
    pub limited_frames: u64,
    pub input_peak_linear: f32,
    pub input_true_peak_linear: f32,
    pub output_peak_linear: f32,
    pub min_gain_applied: f32,
    pub peak_gain_reduction_db: f32,
}

impl Default for OfflineNormalizeStats {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            sanitized_samples: 0,
            limited_frames: 0,
            input_peak_linear: 0.0,
            input_true_peak_linear: 0.0,
            output_peak_linear: 0.0,
            min_gain_applied: 1.0,
            peak_gain_reduction_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    None,
    Global,
    Task,
    Cascade,
}

#[derive(Debug, Default)]
pub struct CancelToken {
    global_cancelled: AtomicBool,
    cancelled_task_id: AtomicU64,
    cascade_from_task_id: AtomicU64,
}

impl CancelToken {
    pub const fn new() -> Self {
        Self {
            global_cancelled: AtomicBool::new(false),
            cancelled_task_id: AtomicU64::new(0),
            cascade_from_task_id: AtomicU64::new(0),
        }
    }

    pub fn cancel_global(&self) {
        self.global_cancelled.store(true, Ordering::Release);
    }

    pub fn cancel_task(&self, task_id: u64) {
        self.cancelled_task_id.store(task_id, Ordering::Release);
    }

    pub fn cancel_cascade(&self, task_id: u64) {
        self.cascade_from_task_id.store(task_id, Ordering::Release);
    }

    pub fn is_global_cancelled(&self) -> bool {
        self.global_cancelled.load(Ordering::Acquire)
    }

    pub fn target_task_cancel(&self) -> Option<u64> {
        let id = self.cancelled_task_id.load(Ordering::Acquire);
        if id == 0 { None } else { Some(id) }
    }

    pub fn cascade_task_cancel(&self) -> Option<u64> {
        let id = self.cascade_from_task_id.load(Ordering::Acquire);
        if id == 0 { None } else { Some(id) }
    }

    pub fn reset(&self) {
        self.global_cancelled.store(false, Ordering::Release);
        self.cancelled_task_id.store(0, Ordering::Release);
        self.cascade_from_task_id.store(0, Ordering::Release);
    }

    pub fn reason_for_task(&self, task_id: u64) -> CancelReason {
        if self.is_global_cancelled() {
            return CancelReason::Global;
        }
        if self.target_task_cancel() == Some(task_id) {
            return CancelReason::Task;
        }
        if self.cascade_task_cancel() == Some(task_id) {
            return CancelReason::Cascade;
        }
        CancelReason::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchRenderWorkerConfig {
    pub block_frames: usize,
    pub fail_fast: bool,
    pub cascade_cancel_on_failure: bool,
}

impl Default for BatchRenderWorkerConfig {
    fn default() -> Self {
        Self {
            block_frames: DEFAULT_BLOCK_FRAMES,
            fail_fast: false,
            cascade_cancel_on_failure: true,
        }
    }
}

impl BatchRenderWorkerConfig {
    pub fn validate(&self) -> Result<(), BatchStemRenderWorkerError> {
        if self.block_frames == 0 || self.block_frames > MAX_BLOCK_FRAMES {
            return Err(BatchStemRenderWorkerError::InvalidBlockFrames {
                block_frames: self.block_frames,
                limit: MAX_BLOCK_FRAMES,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkerStemTask {
    pub slot_index: usize,
    pub spec: StemRenderJobSpec,
    pub status: StemTaskStatus,
    pub progress_bps: u32,
    pub attempts: u8,
    pub last_error: Option<String>,
    pub rendered_bytes: u64,
    pub completed_digest: Option<String>,
    pub measured_lufs: Option<f32>,
    pub applied_gain_db: Option<f32>,
    pub normalize_stats: Option<OfflineNormalizeStats>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchQueueProgressSummary {
    pub total_tasks: usize,
    pub pending_count: usize,
    pub running_count: usize,
    pub completed_count: usize,
    pub failed_count: usize,
    pub cancelled_count: usize,
    pub active_slots: usize,
    pub free_slots: usize,
    pub overall_progress_bps: u32,
    pub overall_progress_ratio: f64,
    pub total_duration_frames: u64,
    pub completed_duration_frames: u64,
    pub weighted_progress_bps: u32,
    pub total_rendered_bytes: u64,
    pub is_finished: bool,
    pub has_failures: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchRenderProgressEvent {
    pub task_id: u64,
    pub attempt: u8,
    pub task_progress_bps: u32,
    pub overall_progress_bps: u32,
    pub weighted_progress_bps: u32,
    pub rendered_frames: u64,
    pub total_frames: u64,
    pub rendered_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemTaskRenderReport {
    pub task_id: u64,
    pub slot_index: usize,
    pub stem_name: String,
    pub status: StemTaskStatus,
    pub progress_bps: u32,
    pub attempts: u8,
    pub max_attempts: u8,
    pub rendered_bytes: u64,
    pub measured_lufs: Option<f32>,
    pub applied_gain_db: Option<f32>,
    pub normalize_stats: Option<OfflineNormalizeStats>,
    pub completed_digest: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchRenderSummary {
    pub schema_version: u32,
    pub queue_name: String,
    pub queue_status: BatchQueueStatus,
    pub progress: BatchQueueProgressSummary,
    pub execution_order: Vec<u64>,
    pub task_reports: Vec<StemTaskRenderReport>,
    pub fnv1a64: u64,
    pub checksum_hex: String,
}

pub trait StemRenderSource {
    fn render_block(
        &mut self,
        task: &StemRenderJobSpec,
        start_frame: u64,
        frame_count: usize,
        attempt: u8,
        out_interleaved: &mut [f32],
    ) -> Result<(), String>;
}
