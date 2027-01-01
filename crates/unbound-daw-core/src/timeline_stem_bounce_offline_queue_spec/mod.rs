use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SUPPORTED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const MAX_TAIL_FRAMES: u64 = 192_000 * 120;
const MIN_PEAK_CEILING_MILLI_DB: i32 = -60_000;
const MAX_PEAK_CEILING_MILLI_DB: i32 = 0;
const MIN_LUFS_MILLI: i32 = -70_000;
const MAX_LUFS_MILLI: i32 = -5_000;
const MIN_TRUE_PEAK_MILLI_DBTP: i32 = -20_000;
const MAX_TRUE_PEAK_MILLI_DBTP: i32 = 0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemSourceKind {
    AudioTrack(u64),
    InstrumentTrack(u64),
    AuxBus(u64),
    GroupBus(u64),
    MasterBus,
}

impl StemSourceKind {
    pub fn slot_category(self) -> SlotCategory {
        match self {
            Self::AudioTrack(_) | Self::InstrumentTrack(_) => SlotCategory::Track,
            Self::AuxBus(_) | Self::GroupBus(_) => SlotCategory::Bus,
            Self::MasterBus => SlotCategory::Master,
        }
    }

    pub fn canonical_tag(self) -> String {
        match self {
            Self::AudioTrack(id) => format!("audio_track:{id}"),
            Self::InstrumentTrack(id) => format!("instrument_track:{id}"),
            Self::AuxBus(id) => format!("aux_bus:{id}"),
            Self::GroupBus(id) => format!("group_bus:{id}"),
            Self::MasterBus => String::from("master_bus"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotCategory {
    Track,
    Bus,
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepth {
    Int16,
    Int24,
    Float32,
    Float64,
}

impl BitDepth {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Int16 => "16bit",
            Self::Int24 => "24bit",
            Self::Float32 => "32f",
            Self::Float64 => "64f",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Surround51 => "5p1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessNormalization {
    Off,
    PeakCeilingMilliDb(i32),
    IntegratedLufsMilli {
        target_milli_lufs: i32,
        true_peak_milli_dbtp: i32,
    },
}

impl LoudnessNormalization {
    pub fn validate(self) -> Result<(), StemBounceError> {
        match self {
            Self::Off => Ok(()),
            Self::PeakCeilingMilliDb(ceiling) => {
                if !(MIN_PEAK_CEILING_MILLI_DB..=MAX_PEAK_CEILING_MILLI_DB).contains(&ceiling) {
                    return Err(StemBounceError::InvalidLoudnessTarget {
                        detail: format!(
                            "峰值归一化上限 {ceiling} 毫分贝超出允许范围 [{MIN_PEAK_CEILING_MILLI_DB}, {MAX_PEAK_CEILING_MILLI_DB}]"
                        ),
                    });
                }
                Ok(())
            }
            Self::IntegratedLufsMilli {
                target_milli_lufs,
                true_peak_milli_dbtp,
            } => {
                if !(MIN_LUFS_MILLI..=MAX_LUFS_MILLI).contains(&target_milli_lufs) {
                    return Err(StemBounceError::InvalidLoudnessTarget {
                        detail: format!(
                            "综合响度目标 {target_milli_lufs} 毫LUFS超出允许范围 [{MIN_LUFS_MILLI}, {MAX_LUFS_MILLI}]"
                        ),
                    });
                }
                if !(MIN_TRUE_PEAK_MILLI_DBTP..=MAX_TRUE_PEAK_MILLI_DBTP)
                    .contains(&true_peak_milli_dbtp)
                {
                    return Err(StemBounceError::InvalidLoudnessTarget {
                        detail: format!(
                            "真峰值上限 {true_peak_milli_dbtp} 毫dBTP超出允许范围 [{MIN_TRUE_PEAK_MILLI_DBTP}, {MAX_TRUE_PEAK_MILLI_DBTP}]"
                        ),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn canonical_tag(self) -> String {
        match self {
            Self::Off => String::from("norm:off"),
            Self::PeakCeilingMilliDb(ceiling) => format!("norm:peak:{ceiling}"),
            Self::IntegratedLufsMilli {
                target_milli_lufs,
                true_peak_milli_dbtp,
            } => format!("norm:lufs:{target_milli_lufs}:tp:{true_peak_milli_dbtp}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RenderRange {
    pub start_frame: u64,
    pub end_frame: u64,
    pub tail_frames: u64,
}

impl RenderRange {
    pub fn validate(self) -> Result<(), StemBounceError> {
        if self.end_frame <= self.start_frame {
            return Err(StemBounceError::InvalidRenderRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                tail_frames: self.tail_frames,
                reason: String::from("结束帧必须严格大于起始帧"),
            });
        }
        if self.tail_frames > MAX_TAIL_FRAMES {
            return Err(StemBounceError::InvalidRenderRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                tail_frames: self.tail_frames,
                reason: format!("尾部延音帧数超过上限 {MAX_TAIL_FRAMES}"),
            });
        }
        let active = self.end_frame - self.start_frame;
        if active.checked_add(self.tail_frames).is_none() {
            return Err(StemBounceError::InvalidRenderRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                tail_frames: self.tail_frames,
                reason: String::from("渲染总帧数发生整数溢出"),
            });
        }
        Ok(())
    }

    pub fn active_frames(self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn total_frames(self) -> Result<u64, StemBounceError> {
        self.validate()?;
        self.active_frames()
            .checked_add(self.tail_frames)
            .ok_or_else(|| StemBounceError::InvalidRenderRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                tail_frames: self.tail_frames,
                reason: String::from("渲染总帧数发生整数溢出"),
            })
    }

    pub fn duration_millis(self, sample_rate_hz: u32) -> Result<u64, StemBounceError> {
        if sample_rate_hz == 0 {
            return Err(StemBounceError::UnsupportedSampleRate { sample_rate_hz });
        }
        let frames = self.total_frames()?;
        let numerator = u128::from(frames) * 1_000u128;
        let millis = numerator / u128::from(sample_rate_hz);
        u64::try_from(millis).map_err(|_| StemBounceError::ArithmeticOverflow {
            context: String::from("渲染时长毫秒换算溢出"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemBounceJobSpec {
    pub job_id: String,
    pub stem_name: String,
    pub source: StemSourceKind,
    pub sample_rate_hz: u32,
    pub bit_depth: BitDepth,
    pub channel_layout: ChannelLayout,
    pub loudness: LoudnessNormalization,
    pub range: RenderRange,
    pub depends_on: BTreeSet<String>,
    pub priority: u16,
    pub max_retries: u8,
    pub output_dir: String,
    pub file_extension: String,
}

impl StemBounceJobSpec {
    pub fn validate(&self) -> Result<(), StemBounceError> {
        if self.job_id.trim().is_empty() {
            return Err(StemBounceError::EmptyField {
                field: String::from("任务标识"),
            });
        }
        if self.stem_name.trim().is_empty() {
            return Err(StemBounceError::EmptyField {
                field: String::from("分轨名称"),
            });
        }
        if self.output_dir.trim().is_empty() {
            return Err(StemBounceError::EmptyField {
                field: String::from("输出目录"),
            });
        }
        if !SUPPORTED_SAMPLE_RATES.contains(&self.sample_rate_hz) {
            return Err(StemBounceError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        let ext = self.file_extension.trim().to_ascii_lowercase();
        if ext != "wav" && ext != "flac" && ext != "aiff" {
            return Err(StemBounceError::UnsupportedExtension {
                extension: self.file_extension.clone(),
            });
        }
        self.loudness.validate()?;
        self.range.validate()?;
        if self.depends_on.contains(&self.job_id) {
            return Err(StemBounceError::SelfDependency {
                job_id: self.job_id.clone(),
            });
        }
        Ok(())
    }

    pub fn estimated_raw_bytes(&self) -> Result<u64, StemBounceError> {
        let frames = self.range.total_frames()?;
        let channels = u128::from(self.channel_layout.channel_count());
        let bytes_per_sample = self.bit_depth.bytes_per_sample() as u128;
        let total = u128::from(frames)
            .checked_mul(channels)
            .and_then(|v| v.checked_mul(bytes_per_sample))
            .ok_or_else(|| StemBounceError::ArithmeticOverflow {
                context: String::from("预估音频字节数溢出"),
            })?;
        u64::try_from(total).map_err(|_| StemBounceError::ArithmeticOverflow {
            context: String::from("预估音频字节数超出范围"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactPathPlan {
    pub job_id: String,
    pub content_hash_hex: String,
    pub final_path: String,
    pub staging_path: String,
    pub collision_suffix: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotQuotaConfig {
    pub max_total_slots: usize,
    pub max_master_slots: usize,
    pub max_bus_slots: usize,
    pub max_track_slots: usize,
}

impl SlotQuotaConfig {
    pub fn validate(self) -> Result<(), StemBounceError> {
        if self.max_total_slots == 0
            || self.max_master_slots == 0
            || self.max_bus_slots == 0
            || self.max_track_slots == 0
        {
            return Err(StemBounceError::InvalidQuotaConfig {
                reason: String::from("总并发槽位与各类别槽位上限均必须大于零"),
            });
        }
        if self.max_master_slots > self.max_total_slots
            || self.max_bus_slots > self.max_total_slots
            || self.max_track_slots > self.max_total_slots
        {
            return Err(StemBounceError::InvalidQuotaConfig {
                reason: String::from("单类别并发槽位上限不能大于总并发槽位上限"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryBackoffConfig {
    pub base_backoff_ticks: u64,
    pub max_backoff_ticks: u64,
}

impl RetryBackoffConfig {
    pub fn validate(self) -> Result<(), StemBounceError> {
        if self.base_backoff_ticks == 0 || self.max_backoff_ticks < self.base_backoff_ticks {
            return Err(StemBounceError::InvalidRetryConfig {
                reason: String::from("基础退避步长必须大于零且最大退避步长不得小于基础步长"),
            });
        }
        Ok(())
    }

    pub fn delay_for_attempt(self, attempt: u8) -> u64 {
        let shift = u32::from(attempt.saturating_sub(1).min(6));
        let factor = 1u64 << shift;
        self.base_backoff_ticks
            .saturating_mul(factor)
            .min(self.max_backoff_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackPolicy {
    KeepCompletedArtifacts,
    AtomicBatchRollback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Pending,
    Ready,
    Running,
    RetryingWait { next_retry_tick: u64 },
    Completed,
    Failed,
    Cancelled,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    TransientIo,
    PluginTimeout,
    DiskFull,
    InvalidAudioBuffer,
    UserAborted,
}

impl FailureKind {
    pub fn is_retryable(self) -> bool {
        matches!(self, Self::TransientIo | Self::PluginTimeout)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureOutcome {
    ScheduledRetry {
        attempt: u8,
        next_retry_tick: u64,
    },
    FailedPermanent {
        cascaded_cancelled: Vec<String>,
        rollback_actions: Vec<RollbackAction>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollbackAction {
    RemoveStagingFile { job_id: String, path: String },
    RemoveCommittedFile { job_id: String, path: String },
    ReleaseSlot { job_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackRecord {
    pub tick: u64,
    pub trigger_job_id: String,
    pub reason: String,
    pub actions: Vec<RollbackAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancellationReport {
    pub cancelled_jobs: Vec<String>,
    pub rollback_actions: Vec<RollbackAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotAllocationSnapshot {
    pub active_total: usize,
    pub active_master: usize,
    pub active_bus: usize,
    pub active_track: usize,
    pub remaining_total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgressSnapshot {
    pub total_frames: u64,
    pub rendered_frames: u64,
    pub permille: u16,
    pub completed_jobs: usize,
    pub running_jobs: usize,
    pub pending_or_ready_jobs: usize,
    pub retrying_jobs: usize,
    pub failed_jobs: usize,
    pub cancelled_or_rolled_back_jobs: usize,
    pub estimated_remaining_ticks: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRuntimeRecord {
    pub spec: StemBounceJobSpec,
    pub artifact: ArtifactPathPlan,
    pub state: JobState,
    pub attempt: u8,
    pub total_frames: u64,
    pub rendered_frames: u64,
    pub last_error: Option<String>,
    pub started_tick: Option<u64>,
    pub finished_tick: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemBounceError {
    EmptyField {
        field: String,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedExtension {
        extension: String,
    },
    InvalidLoudnessTarget {
        detail: String,
    },
    InvalidRenderRange {
        start_frame: u64,
        end_frame: u64,
        tail_frames: u64,
        reason: String,
    },
    InvalidQuotaConfig {
        reason: String,
    },
    InvalidRetryConfig {
        reason: String,
    },
    DuplicateJobId {
        job_id: String,
    },
    JobNotFound {
        job_id: String,
    },
    SelfDependency {
        job_id: String,
    },
    MissingDependency {
        job_id: String,
        missing_dep_id: String,
    },
    DependencyCycle {
        cycle_jobs: Vec<String>,
    },
    InvalidStateTransition {
        job_id: String,
        detail: String,
    },
    InvalidProgressUpdate {
        job_id: String,
        rendered_frames: u64,
        total_frames: u64,
        reason: String,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for StemBounceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "必填字段不能为空：{field}"),
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的导出采样率：{sample_rate_hz} Hz")
            }
            Self::UnsupportedExtension { extension } => {
                write!(f, "不支持的导出文件扩展名：{extension}")
            }
            Self::InvalidLoudnessTarget { detail } => {
                write!(f, "无效的响度归一化配置：{detail}")
            }
            Self::InvalidRenderRange {
                start_frame,
                end_frame,
                tail_frames,
                reason,
            } => write!(
                f,
                "无效的渲染范围（起始={start_frame}，结束={end_frame}，尾长={tail_frames}）：{reason}"
            ),
            Self::InvalidQuotaConfig { reason } => {
                write!(f, "无效的并发槽位配额配置：{reason}")
            }
            Self::InvalidRetryConfig { reason } => {
                write!(f, "无效的重试退避配置：{reason}")
            }
            Self::DuplicateJobId { job_id } => write!(f, "存在重复的并轨任务标识：{job_id}"),
            Self::JobNotFound { job_id } => write!(f, "未找到指定的并轨任务：{job_id}"),
            Self::SelfDependency { job_id } => write!(f, "任务不能依赖自身：{job_id}"),
            Self::MissingDependency {
                job_id,
                missing_dep_id,
            } => write!(
                f,
                "任务 {job_id} 引用了不存在的前置依赖任务：{missing_dep_id}"
            ),
            Self::DependencyCycle { cycle_jobs } => {
                write!(f, "并轨依赖图存在循环依赖：{}", cycle_jobs.join(" -> "))
            }
            Self::InvalidStateTransition { job_id, detail } => {
                write!(f, "任务 {job_id} 状态流转非法：{detail}")
            }
            Self::InvalidProgressUpdate {
                job_id,
                rendered_frames,
                total_frames,
                reason,
            } => write!(
                f,
                "任务 {job_id} 进度上报无效（已渲染={rendered_frames}，总帧数={total_frames}）：{reason}"
            ),
            Self::ArithmeticOverflow { context } => write!(f, "数值计算发生溢出：{context}"),
        }
    }
}

impl std::error::Error for StemBounceError {}

pub struct OfflineBounceQueue {
    quota: SlotQuotaConfig,
    retry_config: RetryBackoffConfig,
    rollback_policy: RollbackPolicy,
    jobs: BTreeMap<String, JobRuntimeRecord>,
    reserved_paths: BTreeSet<String>,
    active_staging_paths: BTreeMap<String, String>,
    committed_paths: BTreeMap<String, String>,
    rollback_journal: Vec<RollbackRecord>,
    first_dispatch_tick: Option<u64>,
    last_activity_tick: Option<u64>,
}

impl OfflineBounceQueue {
    pub fn new(
        quota: SlotQuotaConfig,
        retry_config: RetryBackoffConfig,
        rollback_policy: RollbackPolicy,
    ) -> Result<Self, StemBounceError> {
        quota.validate()?;
        retry_config.validate()?;
        Ok(Self {
            quota,
            retry_config,
            rollback_policy,
            jobs: BTreeMap::new(),
            reserved_paths: BTreeSet::new(),
            active_staging_paths: BTreeMap::new(),
            committed_paths: BTreeMap::new(),
            rollback_journal: Vec::new(),
            first_dispatch_tick: None,
            last_activity_tick: None,
        })
    }

    pub fn enqueue(
        &mut self,
        spec: StemBounceJobSpec,
    ) -> Result<ArtifactPathPlan, StemBounceError> {
        spec.validate()?;
        if self.jobs.contains_key(&spec.job_id) {
            return Err(StemBounceError::DuplicateJobId {
                job_id: spec.job_id,
            });
        }
        let total_frames = spec.range.total_frames()?;
        let artifact = allocate_unique_artifact_path(&spec, &mut self.reserved_paths);
        let record = JobRuntimeRecord {
            spec: spec.clone(),
            artifact: artifact.clone(),
            state: JobState::Pending,
            attempt: 0,
            total_frames,
            rendered_frames: 0,
            last_error: None,
            started_tick: None,
            finished_tick: None,
        };
        self.jobs.insert(spec.job_id, record);
        Ok(artifact)
    }

    pub fn validate_dag(&self) -> Result<Vec<String>, StemBounceError> {
        for (job_id, rec) in &self.jobs {
            for dep in &rec.spec.depends_on {
                if !self.jobs.contains_key(dep) {
                    return Err(StemBounceError::MissingDependency {
                        job_id: job_id.clone(),
                        missing_dep_id: dep.clone(),
                    });
                }
            }
        }

        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (job_id, rec) in &self.jobs {
            indegree.insert(job_id.clone(), rec.spec.depends_on.len());
            adjacency.entry(job_id.clone()).or_default();
            for dep in &rec.spec.depends_on {
                adjacency
                    .entry(dep.clone())
                    .or_default()
                    .insert(job_id.clone());
            }
        }

        let mut ready_set: BTreeSet<(Reverse<u16>, String)> = BTreeSet::new();
        for (job_id, &deg) in &indegree {
            if deg == 0 {
                if let Some(rec) = self.jobs.get(job_id) {
                    ready_set.insert((Reverse(rec.spec.priority), job_id.clone()));
                }
            }
        }

        let mut topo_order = Vec::with_capacity(self.jobs.len());
        while let Some((_, current)) = ready_set.pop_first() {
            topo_order.push(current.clone());
            if let Some(children) = adjacency.get(&current) {
                for child in children {
                    if let Some(deg) = indegree.get_mut(child) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            if let Some(rec) = self.jobs.get(child) {
                                ready_set.insert((Reverse(rec.spec.priority), child.clone()));
                            }
                        }
                    }
                }
            }
        }

        if topo_order.len() != self.jobs.len() {
            let cycle_jobs: Vec<String> = indegree
                .into_iter()
                .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
                .collect();
            return Err(StemBounceError::DependencyCycle { cycle_jobs });
        }

        Ok(topo_order)
    }

    pub fn slot_snapshot(&self) -> SlotAllocationSnapshot {
        let mut active_master = 0usize;
        let mut active_bus = 0usize;
        let mut active_track = 0usize;
        for rec in self.jobs.values() {
            if rec.state == JobState::Running {
                match rec.spec.source.slot_category() {
                    SlotCategory::Master => active_master += 1,
                    SlotCategory::Bus => active_bus += 1,
                    SlotCategory::Track => active_track += 1,
                }
            }
        }
        let active_total = active_master + active_bus + active_track;
        SlotAllocationSnapshot {
            active_total,
            active_master,
            active_bus,
            active_track,
            remaining_total: self.quota.max_total_slots.saturating_sub(active_total),
        }
    }

    pub fn schedule_ready_jobs(&mut self, now_tick: u64) -> Result<Vec<String>, StemBounceError> {
        self.validate_dag()?;
        self.last_activity_tick = Some(now_tick);

        let completed_ids: BTreeSet<String> = self
            .jobs
            .iter()
            .filter_map(|(id, rec)| {
                if rec.state == JobState::Completed {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();

        for rec in self.jobs.values_mut() {
            match rec.state {
                JobState::Pending => {
                    if rec
                        .spec
                        .depends_on
                        .iter()
                        .all(|dep| completed_ids.contains(dep))
                    {
                        rec.state = JobState::Ready;
                    }
                }
                JobState::RetryingWait { next_retry_tick } => {
                    if now_tick >= next_retry_tick
                        && rec
                            .spec
                            .depends_on
                            .iter()
                            .all(|dep| completed_ids.contains(dep))
                    {
                        rec.state = JobState::Ready;
                    }
                }
                _ => {}
            }
        }

        let mut candidates: Vec<(Reverse<u16>, String)> = self
            .jobs
            .iter()
            .filter_map(|(id, rec)| {
                if rec.state == JobState::Ready {
                    Some((Reverse(rec.spec.priority), id.clone()))
                } else {
                    None
                }
            })
            .collect();
        candidates.sort();

        let mut snapshot = self.slot_snapshot();
        let mut dispatched = Vec::new();

        for (_, job_id) in candidates {
            if snapshot.active_total >= self.quota.max_total_slots {
                break;
            }
            let Some(category) = self
                .jobs
                .get(&job_id)
                .map(|rec| rec.spec.source.slot_category())
            else {
                continue;
            };
            let category_ok = match category {
                SlotCategory::Master => snapshot.active_master < self.quota.max_master_slots,
                SlotCategory::Bus => snapshot.active_bus < self.quota.max_bus_slots,
                SlotCategory::Track => snapshot.active_track < self.quota.max_track_slots,
            };
            if !category_ok {
                continue;
            }
            if let Some(rec) = self.jobs.get_mut(&job_id) {
                rec.state = JobState::Running;
                rec.attempt = rec.attempt.saturating_add(1);
                rec.rendered_frames = 0;
                rec.started_tick = Some(now_tick);
                self.active_staging_paths
                    .insert(job_id.clone(), rec.artifact.staging_path.clone());
                if self.first_dispatch_tick.is_none() {
                    self.first_dispatch_tick = Some(now_tick);
                }
                snapshot.active_total += 1;
                match category {
                    SlotCategory::Master => snapshot.active_master += 1,
                    SlotCategory::Bus => snapshot.active_bus += 1,
                    SlotCategory::Track => snapshot.active_track += 1,
                }
                dispatched.push(job_id);
            }
        }

        Ok(dispatched)
    }

    pub fn report_progress(
        &mut self,
        job_id: &str,
        rendered_frames: u64,
        now_tick: u64,
    ) -> Result<u16, StemBounceError> {
        self.last_activity_tick = Some(now_tick);
        let rec = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| StemBounceError::JobNotFound {
                job_id: job_id.to_owned(),
            })?;
        if rec.state != JobState::Running {
            return Err(StemBounceError::InvalidStateTransition {
                job_id: job_id.to_owned(),
                detail: String::from("仅运行中的任务允许上报渲染进度"),
            });
        }
        if rendered_frames < rec.rendered_frames {
            return Err(StemBounceError::InvalidProgressUpdate {
                job_id: job_id.to_owned(),
                rendered_frames,
                total_frames: rec.total_frames,
                reason: String::from("已渲染帧数不能倒退"),
            });
        }
        if rendered_frames > rec.total_frames {
            return Err(StemBounceError::InvalidProgressUpdate {
                job_id: job_id.to_owned(),
                rendered_frames,
                total_frames: rec.total_frames,
                reason: String::from("已渲染帧数超出任务总帧数"),
            });
        }
        rec.rendered_frames = rendered_frames;
        Ok(compute_permille(rendered_frames, rec.total_frames))
    }

    pub fn complete_job(&mut self, job_id: &str, now_tick: u64) -> Result<String, StemBounceError> {
        self.last_activity_tick = Some(now_tick);
        let rec = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| StemBounceError::JobNotFound {
                job_id: job_id.to_owned(),
            })?;
        if rec.state != JobState::Running {
            return Err(StemBounceError::InvalidStateTransition {
                job_id: job_id.to_owned(),
                detail: String::from("仅运行中的任务允许提交完成"),
            });
        }
        rec.state = JobState::Completed;
        rec.rendered_frames = rec.total_frames;
        rec.finished_tick = Some(now_tick);
        rec.last_error = None;
        self.active_staging_paths.remove(job_id);
        let final_path = rec.artifact.final_path.clone();
        self.committed_paths
            .insert(job_id.to_owned(), final_path.clone());
        Ok(final_path)
    }

    pub fn report_failure(
        &mut self,
        job_id: &str,
        kind: FailureKind,
        reason: String,
        now_tick: u64,
    ) -> Result<FailureOutcome, StemBounceError> {
        self.last_activity_tick = Some(now_tick);
        let (attempt, max_retries, staging_path) = {
            let rec = self
                .jobs
                .get(job_id)
                .ok_or_else(|| StemBounceError::JobNotFound {
                    job_id: job_id.to_owned(),
                })?;
            if rec.state != JobState::Running {
                return Err(StemBounceError::InvalidStateTransition {
                    job_id: job_id.to_owned(),
                    detail: String::from("仅运行中的任务允许上报执行失败"),
                });
            }
            (
                rec.attempt,
                rec.spec.max_retries,
                rec.artifact.staging_path.clone(),
            )
        };

        self.active_staging_paths.remove(job_id);

        if kind.is_retryable() && attempt <= max_retries {
            let delay = self.retry_config.delay_for_attempt(attempt);
            let next_retry_tick = now_tick.saturating_add(delay);
            if let Some(rec) = self.jobs.get_mut(job_id) {
                rec.state = JobState::RetryingWait { next_retry_tick };
                rec.rendered_frames = 0;
                rec.last_error = Some(reason.clone());
            }
            self.rollback_journal.push(RollbackRecord {
                tick: now_tick,
                trigger_job_id: job_id.to_owned(),
                reason: format!("可重试失败触发临时产物清理：{reason}"),
                actions: vec![
                    RollbackAction::RemoveStagingFile {
                        job_id: job_id.to_owned(),
                        path: staging_path,
                    },
                    RollbackAction::ReleaseSlot {
                        job_id: job_id.to_owned(),
                    },
                ],
            });
            return Ok(FailureOutcome::ScheduledRetry {
                attempt,
                next_retry_tick,
            });
        }

        let mut rollback_actions = vec![
            RollbackAction::RemoveStagingFile {
                job_id: job_id.to_owned(),
                path: staging_path,
            },
            RollbackAction::ReleaseSlot {
                job_id: job_id.to_owned(),
            },
        ];

        if let Some(rec) = self.jobs.get_mut(job_id) {
            rec.state = JobState::Failed;
            rec.rendered_frames = 0;
            rec.finished_tick = Some(now_tick);
            rec.last_error = Some(reason.clone());
        }

        let dependents = self.collect_transitive_dependents(job_id);
        let mut cascaded_cancelled = Vec::new();
        for dep_id in dependents {
            if let Some(rec) = self.jobs.get_mut(&dep_id) {
                if matches!(
                    rec.state,
                    JobState::Pending
                        | JobState::Ready
                        | JobState::Running
                        | JobState::RetryingWait { .. }
                ) {
                    let was_running = rec.state == JobState::Running;
                    rec.state = JobState::Cancelled;
                    rec.rendered_frames = 0;
                    rec.finished_tick = Some(now_tick);
                    rec.last_error = Some(format!("前置依赖任务 {job_id} 失败导致级联取消"));
                    if was_running {
                        if let Some(path) = self.active_staging_paths.remove(&dep_id) {
                            rollback_actions.push(RollbackAction::RemoveStagingFile {
                                job_id: dep_id.clone(),
                                path,
                            });
                        }
                        rollback_actions.push(RollbackAction::ReleaseSlot {
                            job_id: dep_id.clone(),
                        });
                    }
                    cascaded_cancelled.push(dep_id);
                }
            }
        }

        if self.rollback_policy == RollbackPolicy::AtomicBatchRollback {
            let extra = self.apply_atomic_rollback_actions(now_tick, job_id);
            rollback_actions.extend(extra);
        }

        self.rollback_journal.push(RollbackRecord {
            tick: now_tick,
            trigger_job_id: job_id.to_owned(),
            reason: format!("任务永久失败触发回滚：{reason}"),
            actions: rollback_actions.clone(),
        });

        Ok(FailureOutcome::FailedPermanent {
            cascaded_cancelled,
            rollback_actions,
        })
    }

    pub fn cancel_job(
        &mut self,
        job_id: &str,
        cascade_dependents: bool,
        now_tick: u64,
    ) -> Result<CancellationReport, StemBounceError> {
        self.last_activity_tick = Some(now_tick);
        let state = self
            .jobs
            .get(job_id)
            .ok_or_else(|| StemBounceError::JobNotFound {
                job_id: job_id.to_owned(),
            })?
            .state;
        if matches!(
            state,
            JobState::Completed | JobState::Failed | JobState::Cancelled | JobState::RolledBack
        ) {
            return Err(StemBounceError::InvalidStateTransition {
                job_id: job_id.to_owned(),
                detail: String::from("已终结的任务无法再次取消"),
            });
        }

        let mut targets = BTreeSet::new();
        targets.insert(job_id.to_owned());
        if cascade_dependents {
            for dep in self.collect_transitive_dependents(job_id) {
                targets.insert(dep);
            }
        }

        let mut cancelled_jobs = Vec::new();
        let mut rollback_actions = Vec::new();
        for target_id in targets {
            if let Some(rec) = self.jobs.get_mut(&target_id) {
                if matches!(
                    rec.state,
                    JobState::Pending
                        | JobState::Ready
                        | JobState::Running
                        | JobState::RetryingWait { .. }
                ) {
                    let was_running = rec.state == JobState::Running;
                    rec.state = JobState::Cancelled;
                    rec.rendered_frames = 0;
                    rec.finished_tick = Some(now_tick);
                    rec.last_error = Some(String::from("任务已被用户取消"));
                    if was_running {
                        if let Some(path) = self.active_staging_paths.remove(&target_id) {
                            rollback_actions.push(RollbackAction::RemoveStagingFile {
                                job_id: target_id.clone(),
                                path,
                            });
                        }
                        rollback_actions.push(RollbackAction::ReleaseSlot {
                            job_id: target_id.clone(),
                        });
                    }
                    cancelled_jobs.push(target_id);
                }
            }
        }

        if !rollback_actions.is_empty() {
            self.rollback_journal.push(RollbackRecord {
                tick: now_tick,
                trigger_job_id: job_id.to_owned(),
                reason: String::from("手动取消任务并清理暂存产物"),
                actions: rollback_actions.clone(),
            });
        }

        Ok(CancellationReport {
            cancelled_jobs,
            rollback_actions,
        })
    }

    pub fn progress_snapshot(&self, now_tick: u64) -> ProgressSnapshot {
        let mut total_frames = 0u64;
        let mut rendered_frames = 0u64;
        let mut completed_jobs = 0usize;
        let mut running_jobs = 0usize;
        let mut pending_or_ready_jobs = 0usize;
        let mut retrying_jobs = 0usize;
        let mut failed_jobs = 0usize;
        let mut cancelled_or_rolled_back_jobs = 0usize;

        for rec in self.jobs.values() {
            match rec.state {
                JobState::Pending | JobState::Ready => {
                    pending_or_ready_jobs += 1;
                    total_frames = total_frames.saturating_add(rec.total_frames);
                }
                JobState::Running => {
                    running_jobs += 1;
                    total_frames = total_frames.saturating_add(rec.total_frames);
                    rendered_frames = rendered_frames.saturating_add(rec.rendered_frames);
                }
                JobState::RetryingWait { .. } => {
                    retrying_jobs += 1;
                    total_frames = total_frames.saturating_add(rec.total_frames);
                }
                JobState::Completed => {
                    completed_jobs += 1;
                    total_frames = total_frames.saturating_add(rec.total_frames);
                    rendered_frames = rendered_frames.saturating_add(rec.total_frames);
                }
                JobState::Failed => {
                    failed_jobs += 1;
                }
                JobState::Cancelled | JobState::RolledBack => {
                    cancelled_or_rolled_back_jobs += 1;
                }
            }
        }

        let permille = compute_permille(rendered_frames, total_frames);
        let remaining_frames = total_frames.saturating_sub(rendered_frames);
        let estimated_remaining_ticks = if remaining_frames == 0 {
            Some(0)
        } else {
            match self.first_dispatch_tick {
                Some(start_tick) if now_tick > start_tick && rendered_frames > 0 => {
                    let elapsed = now_tick - start_tick;
                    let numerator = u128::from(remaining_frames) * u128::from(elapsed);
                    let denom = u128::from(rendered_frames);
                    let ceil_ticks = numerator.div_ceil(denom);
                    u64::try_from(ceil_ticks).ok()
                }
                _ => None,
            }
        };

        ProgressSnapshot {
            total_frames,
            rendered_frames,
            permille,
            completed_jobs,
            running_jobs,
            pending_or_ready_jobs,
            retrying_jobs,
            failed_jobs,
            cancelled_or_rolled_back_jobs,
            estimated_remaining_ticks,
        }
    }

    pub fn job(&self, job_id: &str) -> Option<&JobRuntimeRecord> {
        self.jobs.get(job_id)
    }

    pub fn committed_paths(&self) -> &BTreeMap<String, String> {
        &self.committed_paths
    }

    pub fn active_staging_paths(&self) -> &BTreeMap<String, String> {
        &self.active_staging_paths
    }

    pub fn rollback_journal(&self) -> &[RollbackRecord] {
        &self.rollback_journal
    }

    fn collect_transitive_dependents(&self, root_job_id: &str) -> Vec<String> {
        let mut visited = BTreeSet::new();
        let mut frontier = BTreeSet::new();
        frontier.insert(root_job_id.to_owned());

        while let Some(current) = frontier.pop_first() {
            for (candidate_id, rec) in &self.jobs {
                if rec.spec.depends_on.contains(&current) && visited.insert(candidate_id.clone()) {
                    frontier.insert(candidate_id.clone());
                }
            }
        }

        visited.into_iter().collect()
    }

    fn apply_atomic_rollback_actions(
        &mut self,
        now_tick: u64,
        trigger_job_id: &str,
    ) -> Vec<RollbackAction> {
        let mut actions = Vec::new();
        let committed_snapshot: Vec<(String, String)> = self
            .committed_paths
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        self.committed_paths.clear();

        for (completed_id, path) in committed_snapshot {
            if let Some(rec) = self.jobs.get_mut(&completed_id) {
                rec.state = JobState::RolledBack;
                rec.finished_tick = Some(now_tick);
                rec.last_error = Some(format!("因任务 {trigger_job_id} 失败执行批次原子回滚"));
            }
            actions.push(RollbackAction::RemoveCommittedFile {
                job_id: completed_id,
                path,
            });
        }

        let staging_snapshot: Vec<(String, String)> = self
            .active_staging_paths
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        self.active_staging_paths.clear();

        for (running_id, path) in staging_snapshot {
            if let Some(rec) = self.jobs.get_mut(&running_id) {
                rec.state = JobState::RolledBack;
                rec.rendered_frames = 0;
                rec.finished_tick = Some(now_tick);
                rec.last_error = Some(format!("因任务 {trigger_job_id} 失败执行批次原子回滚"));
            }
            actions.push(RollbackAction::RemoveStagingFile {
                job_id: running_id.clone(),
                path,
            });
            actions.push(RollbackAction::ReleaseSlot { job_id: running_id });
        }

        for rec in self.jobs.values_mut() {
            if matches!(
                rec.state,
                JobState::Pending | JobState::Ready | JobState::RetryingWait { .. }
            ) {
                rec.state = JobState::RolledBack;
                rec.finished_tick = Some(now_tick);
                rec.last_error = Some(format!("因任务 {trigger_job_id} 失败取消批次调度"));
            }
        }

        actions
    }
}

pub fn sanitize_stem_slug(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_underscore = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace())
            && !prev_underscore
            && !slug.is_empty()
        {
            slug.push('_');
            prev_underscore = true;
        }
    }
    while slug.ends_with('_') {
        slug.pop();
    }
    if slug.is_empty() {
        String::from("stem")
    } else {
        slug
    }
}

pub fn compute_deterministic_spec_hash(spec: &StemBounceJobSpec) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    let payload = format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        spec.job_id,
        spec.stem_name,
        spec.source.canonical_tag(),
        spec.sample_rate_hz,
        spec.bit_depth.label(),
        spec.channel_layout.label(),
        spec.loudness.canonical_tag(),
        spec.range.start_frame,
        spec.range.end_frame,
        spec.range.tail_frames,
        normalize_dir(&spec.output_dir),
        spec.file_extension.trim().to_ascii_lowercase(),
    );
    for byte in payload.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn normalize_dir(dir: &str) -> String {
    let replaced = dir.trim().replace('\\', "/");
    let trimmed = replaced.trim_end_matches('/');
    if trimmed.is_empty() {
        String::from(".")
    } else {
        trimmed.to_owned()
    }
}

fn allocate_unique_artifact_path(
    spec: &StemBounceJobSpec,
    reserved_paths: &mut BTreeSet<String>,
) -> ArtifactPathPlan {
    let dir = normalize_dir(&spec.output_dir);
    let slug = sanitize_stem_slug(&spec.stem_name);
    let ext = spec.file_extension.trim().to_ascii_lowercase();
    let hash_val = compute_deterministic_spec_hash(spec);
    let hash_hex = format!("{hash_val:016x}");
    let short_hash = &hash_hex[..8];

    let base_stem = format!(
        "{slug}_{}hz_{}_{}_{short_hash}",
        spec.sample_rate_hz,
        spec.bit_depth.label(),
        spec.channel_layout.label()
    );
    let candidate = format!("{dir}/{base_stem}.{ext}");
    if reserved_paths.insert(candidate.clone()) {
        return ArtifactPathPlan {
            job_id: spec.job_id.clone(),
            content_hash_hex: hash_hex,
            staging_path: format!("{candidate}.part"),
            final_path: candidate,
            collision_suffix: None,
        };
    }

    let mut suffix = 2u32;
    loop {
        let alt = format!("{dir}/{base_stem}_v{suffix}.{ext}");
        if reserved_paths.insert(alt.clone()) {
            return ArtifactPathPlan {
                job_id: spec.job_id.clone(),
                content_hash_hex: hash_hex,
                staging_path: format!("{alt}.part"),
                final_path: alt,
                collision_suffix: Some(suffix),
            };
        }
        suffix = suffix.saturating_add(1);
    }
}

fn compute_permille(rendered_frames: u64, total_frames: u64) -> u16 {
    if total_frames == 0 {
        return 1_000;
    }
    let ratio = (u128::from(rendered_frames) * 1_000u128) / u128::from(total_frames);
    let clamped = ratio.min(1_000u128);
    clamped as u16
}

#[cfg(test)]
mod tests;
