use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_NESTING_DEPTH: usize = 8;
const MAX_SUBPROJECTS: usize = 256;
const MAX_INSTANCES_PER_SUBPROJECT: usize = 128;
const DEFAULT_SYNC_TOLERANCE_FRAMES: u64 = 1;
const DEFAULT_SYNC_TOLERANCE_TICKS: u64 = 1;
const DEFAULT_TAIL_FRAMES: u64 = 48_000;
const MAX_PROGRESS_PERMILLE: u16 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubprojectId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProxyInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParentTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentRevision(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TempoMapVersion(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FramePosition(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickPosition(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ProxyRenderState {
    #[default]
    Clean,
    Dirty,
    Queued,
    Rendering,
    Ready,
    Failed,
    Bypassed,
}

impl ProxyRenderState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clean => "已同步",
            Self::Dirty => "待重渲染",
            Self::Queued => "排队中",
            Self::Rendering => "渲染中",
            Self::Ready => "已就绪",
            Self::Failed => "渲染失败",
            Self::Bypassed => "已旁通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirtyReason {
    SourceClipEdited,
    AutomationChanged,
    TempoMapChanged,
    SampleRateChanged,
    ChildSubprojectUpdated,
    ManualInvalidation,
    RelinkedSource,
}

impl DirtyReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SourceClipEdited => "源片段已修改",
            Self::AutomationChanged => "自动化包络已变更",
            Self::TempoMapChanged => "速度映射已更新",
            Self::SampleRateChanged => "采样率已变更",
            Self::ChildSubprojectUpdated => "嵌套子工程已更新",
            Self::ManualInvalidation => "手动标记失效",
            Self::RelinkedSource => "已重联源工程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TimestampSyncMode {
    #[default]
    StrictSampleLocked,
    BeatTickAligned,
    FreeRunningOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ProxyQualityProfile {
    DraftLowLatency,
    #[default]
    BalancedPreview,
    MasteringOffline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelinkOutcome {
    AlreadySynchronized,
    OffsetCorrected,
    TempoRealigned,
    ResampledAndMarkedDirty,
    FailedMissingSource,
}

impl RelinkOutcome {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AlreadySynchronized => "已完成同步",
            Self::OffsetCorrected => "已修正时间偏移",
            Self::TempoRealigned => "已按速度映射重新对齐并标记重渲染",
            Self::ResampledAndMarkedDirty => "采样率不一致，已标记重采样重渲染",
            Self::FailedMissingSource => "源子工程缺失，无法重联",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum SyncHealthStatus {
    #[default]
    Synchronized,
    Drifted,
    StaleVersion,
    Disconnected,
    ConflictPending,
}

impl SyncHealthStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Synchronized => "同步正常",
            Self::Drifted => "时间戳漂移",
            Self::StaleVersion => "版本已过期",
            Self::Disconnected => "源工程已断联",
            Self::ConflictPending => "存在待处理冲突",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubprojectProxySyncError {
    SubprojectNotFound(SubprojectId),
    DuplicateSubproject(SubprojectId),
    ProxyInstanceNotFound(ProxyInstanceId),
    DuplicateProxyInstance(ProxyInstanceId),
    CycleDetected {
        from: SubprojectId,
        to: SubprojectId,
    },
    NestingDepthExceeded {
        max_depth: usize,
        actual_depth: usize,
    },
    SubprojectLimitExceeded {
        max_count: usize,
    },
    InstanceLimitExceeded {
        subproject_id: SubprojectId,
        max_count: usize,
    },
    InvalidSampleRate(u32),
    InvalidDuration,
    InvalidRange {
        start: u64,
        end: u64,
    },
    InvalidProgress(u16),
    TimeDriftOverflow,
    ProxyNotReady(ProxyInstanceId),
    VersionRegression {
        subproject_id: SubprojectId,
        current: u64,
        incoming: u64,
    },
    RenderJobNotFound(u64),
    RenderJobStateMismatch {
        job_id: u64,
        expected: ProxyRenderState,
        actual: ProxyRenderState,
    },
    EmptyLabel,
    CrossLinkLocked(ProxyInstanceId),
}

impl fmt::Display for SubprojectProxySyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SubprojectNotFound(id) => write!(f, "未找到子工程：{}", id.0),
            Self::DuplicateSubproject(id) => write!(f, "子工程编号已存在：{}", id.0),
            Self::ProxyInstanceNotFound(id) => write!(f, "未找到代理实例：{}", id.0),
            Self::DuplicateProxyInstance(id) => write!(f, "代理实例编号已存在：{}", id.0),
            Self::CycleDetected { from, to } => {
                write!(f, "检测到嵌套子工程循环引用：{} -> {}", from.0, to.0)
            }
            Self::NestingDepthExceeded {
                max_depth,
                actual_depth,
            } => write!(
                f,
                "子工程嵌套深度超过上限：最大允许 {}，实际为 {}",
                max_depth, actual_depth
            ),
            Self::SubprojectLimitExceeded { max_count } => {
                write!(f, "子工程总数超过上限：{}", max_count)
            }
            Self::InstanceLimitExceeded {
                subproject_id,
                max_count,
            } => write!(
                f,
                "子工程 {} 的代理实例数量超过上限：{}",
                subproject_id.0, max_count
            ),
            Self::InvalidSampleRate(rate) => write!(f, "采样率必须大于零，当前为：{}", rate),
            Self::InvalidDuration => write!(f, "子工程时长必须大于零"),
            Self::InvalidRange { start, end } => {
                write!(f, "时间区间无效：起始 {} 大于等于结束 {}", start, end)
            }
            Self::InvalidProgress(val) => {
                write!(f, "渲染进度必须在 0 至 1000 之间，当前为：{}", val)
            }
            Self::TimeDriftOverflow => write!(f, "时间戳偏移计算发生数值溢出"),
            Self::ProxyNotReady(id) => write!(f, "代理实例 {} 尚未完成渲染就绪", id.0),
            Self::VersionRegression {
                subproject_id,
                current,
                incoming,
            } => write!(
                f,
                "子工程 {} 版本号发生回退：当前 {}，传入 {}",
                subproject_id.0, current, incoming
            ),
            Self::RenderJobNotFound(job_id) => write!(f, "未找到代理渲染任务：{}", job_id),
            Self::RenderJobStateMismatch {
                job_id,
                expected,
                actual,
            } => write!(
                f,
                "渲染任务 {} 状态不匹配：期望{}，实际{}",
                job_id,
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::EmptyLabel => write!(f, "名称或说明不能为空"),
            Self::CrossLinkLocked(id) => write!(f, "代理实例 {} 已锁定，禁止修改或重联", id.0),
        }
    }
}

impl Error for SubprojectProxySyncError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubprojectNode {
    pub id: SubprojectId,
    pub label_zh: String,
    pub parent_id: Option<SubprojectId>,
    pub child_ids: BTreeSet<SubprojectId>,
    pub content_revision: ContentRevision,
    pub tempo_version: TempoMapVersion,
    pub sample_rate: SampleRateHz,
    pub duration_ticks: u64,
    pub duration_frames: u64,
    pub tail_frames: u64,
    pub source_available: bool,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyInstance {
    pub id: ProxyInstanceId,
    pub subproject_id: SubprojectId,
    pub parent_track_id: ParentTrackId,
    pub parent_start_tick: TickPosition,
    pub parent_start_frame: FramePosition,
    pub anchor_offset_frames: i64,
    pub anchor_offset_ticks: i64,
    pub rendered_revision: ContentRevision,
    pub rendered_tempo_version: TempoMapVersion,
    pub rendered_sample_rate: SampleRateHz,
    pub rendered_duration_frames: u64,
    pub render_state: ProxyRenderState,
    pub dirty_reasons: BTreeSet<DirtyReason>,
    pub quality: ProxyQualityProfile,
    pub sync_mode: TimestampSyncMode,
    pub locked: bool,
    pub active_render_job_id: Option<u64>,
    pub last_relink_outcome: Option<RelinkOutcome>,
    pub last_sync_health: SyncHealthStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyRenderJob {
    pub job_id: u64,
    pub proxy_id: ProxyInstanceId,
    pub subproject_id: SubprojectId,
    pub target_revision: ContentRevision,
    pub target_tempo_version: TempoMapVersion,
    pub target_sample_rate: SampleRateHz,
    pub quality: ProxyQualityProfile,
    pub state: ProxyRenderState,
    pub progress_permille: u16,
    pub error_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyPropagationReport {
    pub root_subproject: SubprojectId,
    pub visited_nodes: BTreeSet<SubprojectId>,
    pub affected_subprojects: BTreeSet<SubprojectId>,
    pub dirty_proxies: BTreeSet<ProxyInstanceId>,
    pub skipped_locked_proxies: BTreeSet<ProxyInstanceId>,
    pub max_depth_reached: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimestampSyncCheck {
    pub proxy_id: ProxyInstanceId,
    pub expected_frame: u64,
    pub actual_frame: u64,
    pub frame_drift: i128,
    pub expected_tick: u64,
    pub actual_tick: u64,
    pub tick_drift: i128,
    pub health: SyncHealthStatus,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyRelinkReceipt {
    pub proxy_id: ProxyInstanceId,
    pub subproject_id: SubprojectId,
    pub outcome: RelinkOutcome,
    pub previous_frame_offset: i64,
    pub new_frame_offset: i64,
    pub previous_tick_offset: i64,
    pub new_tick_offset: i64,
    pub requires_rerender: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubprojectGraphSummary {
    pub total_subprojects: usize,
    pub total_proxies: usize,
    pub clean_proxies: usize,
    pub dirty_proxies: usize,
    pub rendering_proxies: usize,
    pub failed_proxies: usize,
    pub disconnected_proxies: usize,
    pub drifted_proxies: usize,
    pub max_nesting_depth: usize,
}

#[derive(Debug, Clone)]
pub struct SubprojectProxySyncSpec {
    nodes: BTreeMap<SubprojectId, SubprojectNode>,
    instances: BTreeMap<ProxyInstanceId, ProxyInstance>,
    jobs: BTreeMap<u64, ProxyRenderJob>,
    next_job_id: u64,
    frame_tolerance: u64,
    tick_tolerance: u64,
}

impl Default for SubprojectProxySyncSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl SubprojectProxySyncSpec {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            instances: BTreeMap::new(),
            jobs: BTreeMap::new(),
            next_job_id: 1,
            frame_tolerance: DEFAULT_SYNC_TOLERANCE_FRAMES,
            tick_tolerance: DEFAULT_SYNC_TOLERANCE_TICKS,
        }
    }

    pub fn default_tail_frames() -> u64 {
        DEFAULT_TAIL_FRAMES
    }

    pub fn max_nesting_depth() -> usize {
        MAX_NESTING_DEPTH
    }

    pub fn with_tolerances(frame_tolerance: u64, tick_tolerance: u64) -> Self {
        Self {
            nodes: BTreeMap::new(),
            instances: BTreeMap::new(),
            jobs: BTreeMap::new(),
            next_job_id: 1,
            frame_tolerance,
            tick_tolerance,
        }
    }

    pub fn register_subproject(
        &mut self,
        id: SubprojectId,
        label_zh: String,
        sample_rate: SampleRateHz,
        duration_ticks: u64,
        duration_frames: u64,
        checksum: u64,
    ) -> Result<(), SubprojectProxySyncError> {
        if label_zh.trim().is_empty() {
            return Err(SubprojectProxySyncError::EmptyLabel);
        }
        if sample_rate.0 == 0 {
            return Err(SubprojectProxySyncError::InvalidSampleRate(sample_rate.0));
        }
        if duration_ticks == 0 || duration_frames == 0 {
            return Err(SubprojectProxySyncError::InvalidDuration);
        }
        if self.nodes.contains_key(&id) {
            return Err(SubprojectProxySyncError::DuplicateSubproject(id));
        }
        if self.nodes.len() >= MAX_SUBPROJECTS {
            return Err(SubprojectProxySyncError::SubprojectLimitExceeded {
                max_count: MAX_SUBPROJECTS,
            });
        }
        self.nodes.insert(
            id,
            SubprojectNode {
                id,
                label_zh,
                parent_id: None,
                child_ids: BTreeSet::new(),
                content_revision: ContentRevision(1),
                tempo_version: TempoMapVersion(1),
                sample_rate,
                duration_ticks,
                duration_frames,
                tail_frames: DEFAULT_TAIL_FRAMES,
                source_available: true,
                checksum,
            },
        );
        Ok(())
    }

    pub fn link_child_subproject(
        &mut self,
        parent_id: SubprojectId,
        child_id: SubprojectId,
    ) -> Result<(), SubprojectProxySyncError> {
        if !self.nodes.contains_key(&parent_id) {
            return Err(SubprojectProxySyncError::SubprojectNotFound(parent_id));
        }
        if !self.nodes.contains_key(&child_id) {
            return Err(SubprojectProxySyncError::SubprojectNotFound(child_id));
        }
        if parent_id == child_id {
            return Err(SubprojectProxySyncError::CycleDetected {
                from: parent_id,
                to: child_id,
            });
        }
        if self.is_ancestor(child_id, parent_id) {
            return Err(SubprojectProxySyncError::CycleDetected {
                from: parent_id,
                to: child_id,
            });
        }

        let parent_depth = self.node_depth(parent_id);
        let child_subtree_height = self.subtree_height(child_id);
        let combined_depth = parent_depth
            .saturating_add(1)
            .saturating_add(child_subtree_height);
        if combined_depth > MAX_NESTING_DEPTH {
            return Err(SubprojectProxySyncError::NestingDepthExceeded {
                max_depth: MAX_NESTING_DEPTH,
                actual_depth: combined_depth,
            });
        }

        let old_parent = match self.nodes.get(&child_id) {
            Some(node) => node.parent_id,
            None => return Err(SubprojectProxySyncError::SubprojectNotFound(child_id)),
        };
        if let Some(prev_parent_id) = old_parent
            && let Some(prev_parent) = self.nodes.get_mut(&prev_parent_id)
        {
            prev_parent.child_ids.remove(&child_id);
        }

        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.child_ids.insert(child_id);
        }
        if let Some(child) = self.nodes.get_mut(&child_id) {
            child.parent_id = Some(parent_id);
        }
        Ok(())
    }

    pub fn unlink_child_subproject(
        &mut self,
        parent_id: SubprojectId,
        child_id: SubprojectId,
    ) -> Result<(), SubprojectProxySyncError> {
        if !self.nodes.contains_key(&parent_id) {
            return Err(SubprojectProxySyncError::SubprojectNotFound(parent_id));
        }
        if !self.nodes.contains_key(&child_id) {
            return Err(SubprojectProxySyncError::SubprojectNotFound(child_id));
        }
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.child_ids.remove(&child_id);
        }
        if let Some(child) = self.nodes.get_mut(&child_id)
            && child.parent_id == Some(parent_id)
        {
            child.parent_id = None;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn attach_proxy_instance(
        &mut self,
        id: ProxyInstanceId,
        subproject_id: SubprojectId,
        parent_track_id: ParentTrackId,
        parent_start_tick: TickPosition,
        parent_start_frame: FramePosition,
        quality: ProxyQualityProfile,
        sync_mode: TimestampSyncMode,
    ) -> Result<(), SubprojectProxySyncError> {
        let node = match self.nodes.get(&subproject_id) {
            Some(n) => n.clone(),
            None => return Err(SubprojectProxySyncError::SubprojectNotFound(subproject_id)),
        };
        if self.instances.contains_key(&id) {
            return Err(SubprojectProxySyncError::DuplicateProxyInstance(id));
        }
        let existing_count = self
            .instances
            .values()
            .filter(|inst| inst.subproject_id == subproject_id)
            .count();
        if existing_count >= MAX_INSTANCES_PER_SUBPROJECT {
            return Err(SubprojectProxySyncError::InstanceLimitExceeded {
                subproject_id,
                max_count: MAX_INSTANCES_PER_SUBPROJECT,
            });
        }
        self.instances.insert(
            id,
            ProxyInstance {
                id,
                subproject_id,
                parent_track_id,
                parent_start_tick,
                parent_start_frame,
                anchor_offset_frames: 0,
                anchor_offset_ticks: 0,
                rendered_revision: node.content_revision,
                rendered_tempo_version: node.tempo_version,
                rendered_sample_rate: node.sample_rate,
                rendered_duration_frames: node.duration_frames,
                render_state: ProxyRenderState::Clean,
                dirty_reasons: BTreeSet::new(),
                quality,
                sync_mode,
                locked: false,
                active_render_job_id: None,
                last_relink_outcome: None,
                last_sync_health: SyncHealthStatus::Synchronized,
            },
        );
        Ok(())
    }

    pub fn set_source_availability(
        &mut self,
        subproject_id: SubprojectId,
        available: bool,
    ) -> Result<usize, SubprojectProxySyncError> {
        let node = match self.nodes.get_mut(&subproject_id) {
            Some(n) => n,
            None => return Err(SubprojectProxySyncError::SubprojectNotFound(subproject_id)),
        };
        node.source_available = available;
        let mut updated = 0usize;
        for inst in self.instances.values_mut() {
            if inst.subproject_id == subproject_id {
                inst.last_sync_health = if available {
                    if inst.dirty_reasons.is_empty() {
                        SyncHealthStatus::Synchronized
                    } else {
                        SyncHealthStatus::StaleVersion
                    }
                } else {
                    SyncHealthStatus::Disconnected
                };
                updated = updated.saturating_add(1);
            }
        }
        Ok(updated)
    }

    pub fn commit_subproject_revision(
        &mut self,
        subproject_id: SubprojectId,
        new_revision: ContentRevision,
        checksum: u64,
        reason: DirtyReason,
    ) -> Result<DirtyPropagationReport, SubprojectProxySyncError> {
        let current = match self.nodes.get(&subproject_id) {
            Some(n) => n.content_revision,
            None => return Err(SubprojectProxySyncError::SubprojectNotFound(subproject_id)),
        };
        if new_revision.0 < current.0 {
            return Err(SubprojectProxySyncError::VersionRegression {
                subproject_id,
                current: current.0,
                incoming: new_revision.0,
            });
        }
        if let Some(node) = self.nodes.get_mut(&subproject_id) {
            node.content_revision = new_revision;
            node.checksum = checksum;
        }
        self.propagate_dirty_upward(subproject_id, reason)
    }

    pub fn update_tempo_map(
        &mut self,
        subproject_id: SubprojectId,
        new_tempo_version: TempoMapVersion,
        new_duration_frames: u64,
    ) -> Result<DirtyPropagationReport, SubprojectProxySyncError> {
        if new_duration_frames == 0 {
            return Err(SubprojectProxySyncError::InvalidDuration);
        }
        let current = match self.nodes.get(&subproject_id) {
            Some(n) => n.tempo_version,
            None => return Err(SubprojectProxySyncError::SubprojectNotFound(subproject_id)),
        };
        if new_tempo_version.0 < current.0 {
            return Err(SubprojectProxySyncError::VersionRegression {
                subproject_id,
                current: current.0,
                incoming: new_tempo_version.0,
            });
        }
        if let Some(node) = self.nodes.get_mut(&subproject_id) {
            node.tempo_version = new_tempo_version;
            node.duration_frames = new_duration_frames;
        }
        self.propagate_dirty_upward(subproject_id, DirtyReason::TempoMapChanged)
    }

    pub fn change_subproject_sample_rate(
        &mut self,
        subproject_id: SubprojectId,
        new_sample_rate: SampleRateHz,
    ) -> Result<DirtyPropagationReport, SubprojectProxySyncError> {
        if new_sample_rate.0 == 0 {
            return Err(SubprojectProxySyncError::InvalidSampleRate(
                new_sample_rate.0,
            ));
        }
        if let Some(node) = self.nodes.get_mut(&subproject_id) {
            node.sample_rate = new_sample_rate;
        } else {
            return Err(SubprojectProxySyncError::SubprojectNotFound(subproject_id));
        }
        self.propagate_dirty_upward(subproject_id, DirtyReason::SampleRateChanged)
    }

    fn propagate_dirty_upward(
        &mut self,
        root_subproject: SubprojectId,
        root_reason: DirtyReason,
    ) -> Result<DirtyPropagationReport, SubprojectProxySyncError> {
        let mut visited_nodes = BTreeSet::new();
        let mut affected_subprojects = BTreeSet::new();
        let mut dirty_proxies = BTreeSet::new();
        let mut skipped_locked_proxies = BTreeSet::new();
        let mut max_depth_reached = 0usize;

        let mut cursor = Some(root_subproject);
        let mut depth = 0usize;
        while let Some(current_id) = cursor {
            if !visited_nodes.insert(current_id) {
                return Err(SubprojectProxySyncError::CycleDetected {
                    from: root_subproject,
                    to: current_id,
                });
            }
            if depth > MAX_NESTING_DEPTH {
                return Err(SubprojectProxySyncError::NestingDepthExceeded {
                    max_depth: MAX_NESTING_DEPTH,
                    actual_depth: depth,
                });
            }
            affected_subprojects.insert(current_id);
            if depth > max_depth_reached {
                max_depth_reached = depth;
            }
            let reason = if current_id == root_subproject {
                root_reason
            } else {
                DirtyReason::ChildSubprojectUpdated
            };
            if current_id != root_subproject
                && let Some(ancestor) = self.nodes.get_mut(&current_id)
            {
                ancestor.content_revision =
                    ContentRevision(ancestor.content_revision.0.saturating_add(1));
            }
            for inst in self.instances.values_mut() {
                if inst.subproject_id == current_id {
                    if inst.locked {
                        skipped_locked_proxies.insert(inst.id);
                    } else {
                        inst.dirty_reasons.insert(reason);
                        if inst.render_state != ProxyRenderState::Bypassed {
                            inst.render_state = ProxyRenderState::Dirty;
                        }
                        if inst.last_sync_health != SyncHealthStatus::Disconnected {
                            inst.last_sync_health = SyncHealthStatus::StaleVersion;
                        }
                        dirty_proxies.insert(inst.id);
                    }
                }
            }
            cursor = match self.nodes.get(&current_id) {
                Some(n) => n.parent_id,
                None => None,
            };
            depth = depth.saturating_add(1);
        }

        Ok(DirtyPropagationReport {
            root_subproject,
            visited_nodes,
            affected_subprojects,
            dirty_proxies,
            skipped_locked_proxies,
            max_depth_reached,
        })
    }

    pub fn enqueue_render_job(
        &mut self,
        proxy_id: ProxyInstanceId,
    ) -> Result<u64, SubprojectProxySyncError> {
        let (subproject_id, quality, locked) = match self.instances.get(&proxy_id) {
            Some(inst) => (inst.subproject_id, inst.quality, inst.locked),
            None => return Err(SubprojectProxySyncError::ProxyInstanceNotFound(proxy_id)),
        };
        if locked {
            return Err(SubprojectProxySyncError::CrossLinkLocked(proxy_id));
        }
        let node = match self.nodes.get(&subproject_id) {
            Some(n) => n.clone(),
            None => return Err(SubprojectProxySyncError::SubprojectNotFound(subproject_id)),
        };
        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.saturating_add(1);
        self.jobs.insert(
            job_id,
            ProxyRenderJob {
                job_id,
                proxy_id,
                subproject_id,
                target_revision: node.content_revision,
                target_tempo_version: node.tempo_version,
                target_sample_rate: node.sample_rate,
                quality,
                state: ProxyRenderState::Queued,
                progress_permille: 0,
                error_zh: None,
            },
        );
        if let Some(inst) = self.instances.get_mut(&proxy_id) {
            inst.render_state = ProxyRenderState::Queued;
            inst.active_render_job_id = Some(job_id);
        }
        Ok(job_id)
    }

    pub fn start_render_job(&mut self, job_id: u64) -> Result<(), SubprojectProxySyncError> {
        let proxy_id = match self.jobs.get_mut(&job_id) {
            Some(job) => {
                if job.state != ProxyRenderState::Queued {
                    return Err(SubprojectProxySyncError::RenderJobStateMismatch {
                        job_id,
                        expected: ProxyRenderState::Queued,
                        actual: job.state,
                    });
                }
                job.state = ProxyRenderState::Rendering;
                job.proxy_id
            }
            None => return Err(SubprojectProxySyncError::RenderJobNotFound(job_id)),
        };
        if let Some(inst) = self.instances.get_mut(&proxy_id) {
            inst.render_state = ProxyRenderState::Rendering;
        }
        Ok(())
    }

    pub fn update_render_progress(
        &mut self,
        job_id: u64,
        progress_permille: u16,
    ) -> Result<(), SubprojectProxySyncError> {
        if progress_permille > MAX_PROGRESS_PERMILLE {
            return Err(SubprojectProxySyncError::InvalidProgress(progress_permille));
        }
        match self.jobs.get_mut(&job_id) {
            Some(job) => {
                if job.state != ProxyRenderState::Rendering {
                    return Err(SubprojectProxySyncError::RenderJobStateMismatch {
                        job_id,
                        expected: ProxyRenderState::Rendering,
                        actual: job.state,
                    });
                }
                job.progress_permille = progress_permille;
                Ok(())
            }
            None => Err(SubprojectProxySyncError::RenderJobNotFound(job_id)),
        }
    }

    pub fn complete_render_job(
        &mut self,
        job_id: u64,
        rendered_duration_frames: u64,
    ) -> Result<ProxyRenderState, SubprojectProxySyncError> {
        if rendered_duration_frames == 0 {
            return Err(SubprojectProxySyncError::InvalidDuration);
        }
        let job_snapshot = match self.jobs.get_mut(&job_id) {
            Some(job) => {
                if job.state != ProxyRenderState::Rendering {
                    return Err(SubprojectProxySyncError::RenderJobStateMismatch {
                        job_id,
                        expected: ProxyRenderState::Rendering,
                        actual: job.state,
                    });
                }
                job.state = ProxyRenderState::Ready;
                job.progress_permille = MAX_PROGRESS_PERMILLE;
                job.clone()
            }
            None => return Err(SubprojectProxySyncError::RenderJobNotFound(job_id)),
        };
        let node = match self.nodes.get(&job_snapshot.subproject_id) {
            Some(n) => n.clone(),
            None => {
                return Err(SubprojectProxySyncError::SubprojectNotFound(
                    job_snapshot.subproject_id,
                ));
            }
        };
        let next_state = if let Some(inst) = self.instances.get_mut(&job_snapshot.proxy_id) {
            inst.rendered_revision = job_snapshot.target_revision;
            inst.rendered_tempo_version = job_snapshot.target_tempo_version;
            inst.rendered_sample_rate = job_snapshot.target_sample_rate;
            inst.rendered_duration_frames = rendered_duration_frames;
            inst.active_render_job_id = None;
            let stale_revision = node.content_revision.0 > job_snapshot.target_revision.0;
            let stale_tempo = node.tempo_version.0 > job_snapshot.target_tempo_version.0;
            let stale_rate = node.sample_rate != job_snapshot.target_sample_rate;
            if stale_revision || stale_tempo || stale_rate {
                inst.dirty_reasons.clear();
                if stale_revision {
                    inst.dirty_reasons.insert(DirtyReason::SourceClipEdited);
                }
                if stale_tempo {
                    inst.dirty_reasons.insert(DirtyReason::TempoMapChanged);
                }
                if stale_rate {
                    inst.dirty_reasons.insert(DirtyReason::SampleRateChanged);
                }
                inst.render_state = ProxyRenderState::Dirty;
                inst.last_sync_health = SyncHealthStatus::StaleVersion;
                ProxyRenderState::Dirty
            } else {
                inst.dirty_reasons.clear();
                inst.render_state = ProxyRenderState::Ready;
                inst.last_sync_health = if node.source_available {
                    SyncHealthStatus::Synchronized
                } else {
                    SyncHealthStatus::Disconnected
                };
                ProxyRenderState::Ready
            }
        } else {
            return Err(SubprojectProxySyncError::ProxyInstanceNotFound(
                job_snapshot.proxy_id,
            ));
        };
        Ok(next_state)
    }

    pub fn fail_render_job(
        &mut self,
        job_id: u64,
        error_zh: String,
    ) -> Result<(), SubprojectProxySyncError> {
        if error_zh.trim().is_empty() {
            return Err(SubprojectProxySyncError::EmptyLabel);
        }
        let proxy_id = match self.jobs.get_mut(&job_id) {
            Some(job) => {
                if job.state != ProxyRenderState::Rendering && job.state != ProxyRenderState::Queued
                {
                    return Err(SubprojectProxySyncError::RenderJobStateMismatch {
                        job_id,
                        expected: ProxyRenderState::Rendering,
                        actual: job.state,
                    });
                }
                job.state = ProxyRenderState::Failed;
                job.error_zh = Some(error_zh);
                job.proxy_id
            }
            None => return Err(SubprojectProxySyncError::RenderJobNotFound(job_id)),
        };
        if let Some(inst) = self.instances.get_mut(&proxy_id) {
            inst.render_state = ProxyRenderState::Failed;
            inst.active_render_job_id = None;
            inst.last_sync_health = SyncHealthStatus::ConflictPending;
        }
        Ok(())
    }

    pub fn evaluate_sync_health(
        &mut self,
        proxy_id: ProxyInstanceId,
        expected_parent_frame: u64,
        expected_parent_tick: u64,
    ) -> Result<TimestampSyncCheck, SubprojectProxySyncError> {
        let (subproject_id, actual_frame, actual_tick, rendered_rev, rendered_tempo, rendered_rate) =
            match self.instances.get(&proxy_id) {
                Some(inst) => {
                    let eff_frame =
                        apply_signed_offset(inst.parent_start_frame.0, inst.anchor_offset_frames)?;
                    let eff_tick =
                        apply_signed_offset(inst.parent_start_tick.0, inst.anchor_offset_ticks)?;
                    (
                        inst.subproject_id,
                        eff_frame,
                        eff_tick,
                        inst.rendered_revision,
                        inst.rendered_tempo_version,
                        inst.rendered_sample_rate,
                    )
                }
                None => return Err(SubprojectProxySyncError::ProxyInstanceNotFound(proxy_id)),
            };
        let node = match self.nodes.get(&subproject_id) {
            Some(n) => n,
            None => return Err(SubprojectProxySyncError::SubprojectNotFound(subproject_id)),
        };

        let frame_drift = i128::from(actual_frame) - i128::from(expected_parent_frame);
        let tick_drift = i128::from(actual_tick) - i128::from(expected_parent_tick);
        let within_frame = frame_drift.unsigned_abs() <= u128::from(self.frame_tolerance);
        let within_tick = tick_drift.unsigned_abs() <= u128::from(self.tick_tolerance);
        let within_tolerance = within_frame && within_tick;

        let health = if !node.source_available {
            SyncHealthStatus::Disconnected
        } else if node.sample_rate != rendered_rate
            || node.content_revision != rendered_rev
            || node.tempo_version != rendered_tempo
        {
            SyncHealthStatus::StaleVersion
        } else if !within_tolerance {
            SyncHealthStatus::Drifted
        } else {
            SyncHealthStatus::Synchronized
        };

        if let Some(inst) = self.instances.get_mut(&proxy_id) {
            inst.last_sync_health = health;
        }

        Ok(TimestampSyncCheck {
            proxy_id,
            expected_frame: expected_parent_frame,
            actual_frame,
            frame_drift,
            expected_tick: expected_parent_tick,
            actual_tick,
            tick_drift,
            health,
            within_tolerance,
        })
    }

    pub fn relink_and_resync_proxy(
        &mut self,
        proxy_id: ProxyInstanceId,
        expected_parent_frame: u64,
        expected_parent_tick: u64,
    ) -> Result<ProxyRelinkReceipt, SubprojectProxySyncError> {
        let inst_snapshot = match self.instances.get(&proxy_id) {
            Some(inst) => inst.clone(),
            None => return Err(SubprojectProxySyncError::ProxyInstanceNotFound(proxy_id)),
        };
        if inst_snapshot.locked {
            return Err(SubprojectProxySyncError::CrossLinkLocked(proxy_id));
        }
        let node = match self.nodes.get(&inst_snapshot.subproject_id) {
            Some(n) => n.clone(),
            None => {
                return Err(SubprojectProxySyncError::SubprojectNotFound(
                    inst_snapshot.subproject_id,
                ));
            }
        };

        let previous_frame_offset = inst_snapshot.anchor_offset_frames;
        let previous_tick_offset = inst_snapshot.anchor_offset_ticks;

        if !node.source_available {
            if let Some(inst) = self.instances.get_mut(&proxy_id) {
                inst.last_relink_outcome = Some(RelinkOutcome::FailedMissingSource);
                inst.last_sync_health = SyncHealthStatus::Disconnected;
            }
            return Ok(ProxyRelinkReceipt {
                proxy_id,
                subproject_id: node.id,
                outcome: RelinkOutcome::FailedMissingSource,
                previous_frame_offset,
                new_frame_offset: previous_frame_offset,
                previous_tick_offset,
                new_tick_offset: previous_tick_offset,
                requires_rerender: false,
            });
        }

        let new_frame_offset =
            compute_signed_offset(inst_snapshot.parent_start_frame.0, expected_parent_frame)?;
        let new_tick_offset =
            compute_signed_offset(inst_snapshot.parent_start_tick.0, expected_parent_tick)?;

        let rate_changed = node.sample_rate != inst_snapshot.rendered_sample_rate;
        let tempo_changed = node.tempo_version != inst_snapshot.rendered_tempo_version;
        let rev_changed = node.content_revision != inst_snapshot.rendered_revision;
        let offset_changed =
            new_frame_offset != previous_frame_offset || new_tick_offset != previous_tick_offset;

        let (outcome, requires_rerender) = if rate_changed {
            (RelinkOutcome::ResampledAndMarkedDirty, true)
        } else if tempo_changed {
            (RelinkOutcome::TempoRealigned, true)
        } else if rev_changed {
            (RelinkOutcome::OffsetCorrected, true)
        } else if offset_changed {
            (RelinkOutcome::OffsetCorrected, false)
        } else {
            (RelinkOutcome::AlreadySynchronized, false)
        };

        if let Some(inst) = self.instances.get_mut(&proxy_id) {
            inst.anchor_offset_frames = new_frame_offset;
            inst.anchor_offset_ticks = new_tick_offset;
            inst.last_relink_outcome = Some(outcome);
            if requires_rerender {
                if rate_changed {
                    inst.dirty_reasons.insert(DirtyReason::SampleRateChanged);
                }
                if tempo_changed {
                    inst.dirty_reasons.insert(DirtyReason::TempoMapChanged);
                }
                if rev_changed {
                    inst.dirty_reasons.insert(DirtyReason::RelinkedSource);
                }
                if inst.render_state != ProxyRenderState::Bypassed {
                    inst.render_state = ProxyRenderState::Dirty;
                }
                inst.last_sync_health = SyncHealthStatus::StaleVersion;
            } else {
                inst.last_sync_health = SyncHealthStatus::Synchronized;
            }
        }

        Ok(ProxyRelinkReceipt {
            proxy_id,
            subproject_id: node.id,
            outcome,
            previous_frame_offset,
            new_frame_offset,
            previous_tick_offset,
            new_tick_offset,
            requires_rerender,
        })
    }

    pub fn relink_all_drifted(
        &mut self,
        expected_positions: &BTreeMap<ProxyInstanceId, (u64, u64)>,
    ) -> Result<Vec<ProxyRelinkReceipt>, SubprojectProxySyncError> {
        let mut receipts = Vec::new();
        for (proxy_id, (expected_frame, expected_tick)) in expected_positions {
            let locked = match self.instances.get(proxy_id) {
                Some(inst) => inst.locked,
                None => return Err(SubprojectProxySyncError::ProxyInstanceNotFound(*proxy_id)),
            };
            if locked {
                continue;
            }
            let receipt =
                self.relink_and_resync_proxy(*proxy_id, *expected_frame, *expected_tick)?;
            receipts.push(receipt);
        }
        Ok(receipts)
    }

    pub fn set_proxy_locked(
        &mut self,
        proxy_id: ProxyInstanceId,
        locked: bool,
    ) -> Result<(), SubprojectProxySyncError> {
        match self.instances.get_mut(&proxy_id) {
            Some(inst) => {
                inst.locked = locked;
                Ok(())
            }
            None => Err(SubprojectProxySyncError::ProxyInstanceNotFound(proxy_id)),
        }
    }

    pub fn set_proxy_bypassed(
        &mut self,
        proxy_id: ProxyInstanceId,
        bypassed: bool,
    ) -> Result<(), SubprojectProxySyncError> {
        match self.instances.get_mut(&proxy_id) {
            Some(inst) => {
                if inst.locked {
                    return Err(SubprojectProxySyncError::CrossLinkLocked(proxy_id));
                }
                inst.render_state = if bypassed {
                    ProxyRenderState::Bypassed
                } else if inst.dirty_reasons.is_empty() {
                    ProxyRenderState::Ready
                } else {
                    ProxyRenderState::Dirty
                };
                Ok(())
            }
            None => Err(SubprojectProxySyncError::ProxyInstanceNotFound(proxy_id)),
        }
    }

    pub fn topological_render_order(&self) -> Result<Vec<SubprojectId>, SubprojectProxySyncError> {
        let mut visited = BTreeSet::new();
        let mut active_stack = BTreeSet::new();
        let mut order = Vec::new();
        for id in self.nodes.keys() {
            if !visited.contains(id) {
                self.visit_post_order(*id, &mut visited, &mut active_stack, &mut order)?;
            }
        }
        Ok(order)
    }

    fn visit_post_order(
        &self,
        id: SubprojectId,
        visited: &mut BTreeSet<SubprojectId>,
        active_stack: &mut BTreeSet<SubprojectId>,
        order: &mut Vec<SubprojectId>,
    ) -> Result<(), SubprojectProxySyncError> {
        active_stack.insert(id);
        if let Some(node) = self.nodes.get(&id) {
            for child_id in &node.child_ids {
                if active_stack.contains(child_id) {
                    return Err(SubprojectProxySyncError::CycleDetected {
                        from: id,
                        to: *child_id,
                    });
                }
                if !visited.contains(child_id) {
                    self.visit_post_order(*child_id, visited, active_stack, order)?;
                }
            }
        }
        active_stack.remove(&id);
        visited.insert(id);
        order.push(id);
        Ok(())
    }

    pub fn subproject(&self, id: SubprojectId) -> Option<&SubprojectNode> {
        self.nodes.get(&id)
    }

    pub fn proxy_instance(&self, id: ProxyInstanceId) -> Option<&ProxyInstance> {
        self.instances.get(&id)
    }

    pub fn render_job(&self, job_id: u64) -> Option<&ProxyRenderJob> {
        self.jobs.get(&job_id)
    }

    pub fn summarize(&self) -> SubprojectGraphSummary {
        let mut clean_proxies = 0usize;
        let mut dirty_proxies = 0usize;
        let mut rendering_proxies = 0usize;
        let mut failed_proxies = 0usize;
        let mut disconnected_proxies = 0usize;
        let mut drifted_proxies = 0usize;

        for inst in self.instances.values() {
            match inst.render_state {
                ProxyRenderState::Clean | ProxyRenderState::Ready => {
                    clean_proxies = clean_proxies.saturating_add(1);
                }
                ProxyRenderState::Dirty => {
                    dirty_proxies = dirty_proxies.saturating_add(1);
                }
                ProxyRenderState::Queued | ProxyRenderState::Rendering => {
                    rendering_proxies = rendering_proxies.saturating_add(1);
                }
                ProxyRenderState::Failed => {
                    failed_proxies = failed_proxies.saturating_add(1);
                }
                ProxyRenderState::Bypassed => {}
            }
            if inst.last_sync_health == SyncHealthStatus::Disconnected {
                disconnected_proxies = disconnected_proxies.saturating_add(1);
            }
            if inst.last_sync_health == SyncHealthStatus::Drifted {
                drifted_proxies = drifted_proxies.saturating_add(1);
            }
        }

        let mut max_nesting_depth = 0usize;
        for id in self.nodes.keys() {
            let depth = self.node_depth(*id);
            if depth > max_nesting_depth {
                max_nesting_depth = depth;
            }
        }

        SubprojectGraphSummary {
            total_subprojects: self.nodes.len(),
            total_proxies: self.instances.len(),
            clean_proxies,
            dirty_proxies,
            rendering_proxies,
            failed_proxies,
            disconnected_proxies,
            drifted_proxies,
            max_nesting_depth,
        }
    }

    fn is_ancestor(&self, possible_ancestor: SubprojectId, start: SubprojectId) -> bool {
        let mut visited = BTreeSet::new();
        let mut cursor = Some(start);
        while let Some(current) = cursor {
            if !visited.insert(current) {
                return false;
            }
            if current == possible_ancestor {
                return true;
            }
            cursor = match self.nodes.get(&current) {
                Some(n) => n.parent_id,
                None => None,
            };
        }
        false
    }

    fn node_depth(&self, id: SubprojectId) -> usize {
        let mut depth = 0usize;
        let mut visited = BTreeSet::new();
        let mut cursor = match self.nodes.get(&id) {
            Some(n) => n.parent_id,
            None => None,
        };
        while let Some(parent_id) = cursor {
            if !visited.insert(parent_id) {
                break;
            }
            depth = depth.saturating_add(1);
            cursor = match self.nodes.get(&parent_id) {
                Some(n) => n.parent_id,
                None => None,
            };
        }
        depth
    }

    fn subtree_height(&self, id: SubprojectId) -> usize {
        let mut visited = BTreeSet::new();
        self.subtree_height_inner(id, &mut visited)
    }

    fn subtree_height_inner(
        &self,
        id: SubprojectId,
        visited: &mut BTreeSet<SubprojectId>,
    ) -> usize {
        if !visited.insert(id) {
            return 0;
        }
        let mut best = 0usize;
        if let Some(node) = self.nodes.get(&id) {
            for child_id in &node.child_ids {
                let candidate =
                    1usize.saturating_add(self.subtree_height_inner(*child_id, visited));
                if candidate > best {
                    best = candidate;
                }
            }
        }
        best
    }
}

fn apply_signed_offset(base: u64, offset: i64) -> Result<u64, SubprojectProxySyncError> {
    let combined = i128::from(base) + i128::from(offset);
    if combined < 0 || combined > i128::from(u64::MAX) {
        return Err(SubprojectProxySyncError::TimeDriftOverflow);
    }
    Ok(combined as u64)
}

fn compute_signed_offset(base: u64, expected: u64) -> Result<i64, SubprojectProxySyncError> {
    let diff = i128::from(expected) - i128::from(base);
    if diff < i128::from(i64::MIN) || diff > i128::from(i64::MAX) {
        return Err(SubprojectProxySyncError::TimeDriftOverflow);
    }
    Ok(diff as i64)
}

#[cfg(test)]
mod tests;
