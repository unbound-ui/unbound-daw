use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_PROJECT_NAME_LEN: usize = 128;
const MAX_TITLE_LEN: usize = 160;
const MAX_BODY_LEN: usize = 4096;
const MAX_AUTHOR_LEN: usize = 96;
const MAX_LABEL_LEN: usize = 160;
const MAX_SUMMARY_LEN: usize = 1024;
const MAX_TAG_LEN: usize = 48;
const MAX_TAGS_PER_ITEM: usize = 16;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_PPQ_TICK: u16 = 959;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionNotesError {
    EmptyField {
        field: &'static str,
    },
    TextTooLong {
        field: &'static str,
        len: usize,
        max: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidRange {
        start_sample: u64,
        end_sample: u64,
    },
    InvalidBeatPosition {
        reason: &'static str,
    },
    SamplePositionOverflow,
    DuplicatePinId {
        pin_id: u64,
    },
    PinNotFound {
        pin_id: u64,
    },
    DuplicateTodoId {
        todo_id: u64,
    },
    TodoNotFound {
        todo_id: u64,
    },
    DuplicateAnnotationId {
        annotation_id: u64,
    },
    AnnotationNotFound {
        annotation_id: u64,
    },
    InvalidSnapshotPair {
        base_version: u64,
        target_version: u64,
    },
    InvalidStatusTransition {
        todo_id: u64,
        from: TodoStatus,
        to: TodoStatus,
    },
    BlockedByOpenDependencies {
        todo_id: u64,
        blockers: BTreeSet<u64>,
    },
    DependencyCycle {
        todo_id: u64,
        depends_on: u64,
    },
    SelfDependency {
        todo_id: u64,
    },
    TagLimitExceeded {
        max: usize,
    },
    InvalidTag {
        tag: String,
    },
}

impl fmt::Display for SessionNotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "字段“{field}”不能为空"),
            Self::TextTooLong { field, len, max } => {
                write!(f, "字段“{field}”长度为 {len}，超过上限 {max}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 无效，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
                )
            }
            Self::InvalidRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "时间区间无效：起始采样点 {start_sample} 大于结束采样点 {end_sample}"
            ),
            Self::InvalidBeatPosition { reason } => write!(f, "小节拍位置无效：{reason}"),
            Self::SamplePositionOverflow => write!(f, "时间戳采样位置计算溢出"),
            Self::DuplicatePinId { pin_id } => write!(f, "时间戳锚点编号 {pin_id} 已存在"),
            Self::PinNotFound { pin_id } => write!(f, "未找到时间戳锚点 {pin_id}"),
            Self::DuplicateTodoId { todo_id } => write!(f, "混音待办编号 {todo_id} 已存在"),
            Self::TodoNotFound { todo_id } => write!(f, "未找到混音待办 {todo_id}"),
            Self::DuplicateAnnotationId { annotation_id } => {
                write!(f, "版本差异批注编号 {annotation_id} 已存在")
            }
            Self::AnnotationNotFound { annotation_id } => {
                write!(f, "未找到版本差异批注 {annotation_id}")
            }
            Self::InvalidSnapshotPair {
                base_version,
                target_version,
            } => write!(
                f,
                "版本差异快照区间无效：基准版本 {base_version} 必须小于目标版本 {target_version}"
            ),
            Self::InvalidStatusTransition { todo_id, from, to } => {
                write!(f, "混音待办 {todo_id} 不允许从状态“{from}”变更为“{to}”")
            }
            Self::BlockedByOpenDependencies { todo_id, blockers } => {
                let ids = blockers
                    .iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join("、");
                write!(f, "混音待办 {todo_id} 仍被未完成前置项阻塞：{ids}")
            }
            Self::DependencyCycle {
                todo_id,
                depends_on,
            } => write!(f, "混音待办依赖存在环：{todo_id} -> {depends_on}"),
            Self::SelfDependency { todo_id } => {
                write!(f, "混音待办 {todo_id} 不能依赖自身")
            }
            Self::TagLimitExceeded { max } => write!(f, "标签数量超过上限 {max}"),
            Self::InvalidTag { tag } => {
                write!(f, "标签“{tag}”无效，标签必须非空且不能包含空白字符")
            }
        }
    }
}

impl std::error::Error for SessionNotesError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorKind {
    SampleFrame,
    BarBeatTick,
    TimecodeRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimestampAnchor {
    pub kind: AnchorKind,
    pub sample_frame: u64,
    pub end_sample_frame: Option<u64>,
    pub sample_rate_hz: u32,
    pub bar: Option<u32>,
    pub beat: Option<u16>,
    pub tick: Option<u16>,
}

impl TimestampAnchor {
    pub fn at_sample(sample_frame: u64, sample_rate_hz: u32) -> Result<Self, SessionNotesError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            kind: AnchorKind::SampleFrame,
            sample_frame,
            end_sample_frame: None,
            sample_rate_hz,
            bar: None,
            beat: None,
            tick: None,
        })
    }

    pub fn sample_range(
        start_sample: u64,
        end_sample: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, SessionNotesError> {
        validate_sample_rate(sample_rate_hz)?;
        if start_sample > end_sample {
            return Err(SessionNotesError::InvalidRange {
                start_sample,
                end_sample,
            });
        }
        Ok(Self {
            kind: AnchorKind::TimecodeRange,
            sample_frame: start_sample,
            end_sample_frame: Some(end_sample),
            sample_rate_hz,
            bar: None,
            beat: None,
            tick: None,
        })
    }

    pub fn at_bar_beat(
        sample_frame: u64,
        sample_rate_hz: u32,
        bar: u32,
        beat: u16,
        tick: u16,
    ) -> Result<Self, SessionNotesError> {
        validate_sample_rate(sample_rate_hz)?;
        if bar == 0 {
            return Err(SessionNotesError::InvalidBeatPosition {
                reason: "小节号必须从 1 开始",
            });
        }
        if beat == 0 {
            return Err(SessionNotesError::InvalidBeatPosition {
                reason: "拍号必须从 1 开始",
            });
        }
        if tick > MAX_PPQ_TICK {
            return Err(SessionNotesError::InvalidBeatPosition {
                reason: "细分刻度必须位于 0..=959 之间",
            });
        }
        Ok(Self {
            kind: AnchorKind::BarBeatTick,
            sample_frame,
            end_sample_frame: None,
            sample_rate_hz,
            bar: Some(bar),
            beat: Some(beat),
            tick: Some(tick),
        })
    }

    pub fn position_ms(&self) -> u64 {
        sample_to_ms(self.sample_frame, self.sample_rate_hz)
    }

    pub fn end_position_ms(&self) -> u64 {
        match self.end_sample_frame {
            Some(end) => sample_to_ms(end, self.sample_rate_hz),
            None => self.position_ms(),
        }
    }

    pub fn duration_samples(&self) -> u64 {
        match self.end_sample_frame {
            Some(end) => end.saturating_sub(self.sample_frame),
            None => 0,
        }
    }

    pub fn duration_ms(&self) -> u64 {
        sample_to_ms(self.duration_samples(), self.sample_rate_hz)
    }

    pub fn format_mmss_ms(&self) -> String {
        let total_ms = self.position_ms();
        let minutes = total_ms / 60_000;
        let seconds = (total_ms / 1_000) % 60;
        let millis = total_ms % 1_000;
        format!("{minutes:02}:{seconds:02}.{millis:03}")
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let start_a = self.position_ms();
        let end_a = self.end_position_ms();
        let start_b = other.position_ms();
        let end_b = other.end_position_ms();
        start_a <= end_b && start_b <= end_a
    }

    pub fn relocate_by_offset(&self, delta_samples: i64) -> Result<Self, SessionNotesError> {
        let new_start = apply_sample_offset(self.sample_frame, delta_samples)?;
        let new_end = match self.end_sample_frame {
            Some(end) => Some(apply_sample_offset(end, delta_samples)?),
            None => None,
        };
        Ok(Self {
            kind: self.kind,
            sample_frame: new_start,
            end_sample_frame: new_end,
            sample_rate_hz: self.sample_rate_hz,
            bar: self.bar,
            beat: self.beat,
            tick: self.tick,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PinCategory {
    MixIssue,
    Arrangement,
    VocalEdit,
    Mastering,
    ClientFeedback,
    Reference,
}

impl fmt::Display for PinCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::MixIssue => "混音问题",
            Self::Arrangement => "编曲调整",
            Self::VocalEdit => "人声编辑",
            Self::Mastering => "母带处理",
            Self::ClientFeedback => "客户反馈",
            Self::Reference => "参考对标",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PinSeverity {
    Info,
    Minor,
    Major,
    Blocker,
}

impl fmt::Display for PinSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Info => "提示",
            Self::Minor => "轻微",
            Self::Major => "重要",
            Self::Blocker => "阻塞",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimestampPin {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub author: String,
    pub anchor: TimestampAnchor,
    pub track_ids: BTreeSet<u64>,
    pub category: PinCategory,
    pub severity: PinSeverity,
    pub tags: BTreeSet<String>,
    pub resolved: bool,
    pub archived: bool,
    pub created_at_epoch_sec: u64,
    pub updated_at_epoch_sec: u64,
    pub revision: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TodoStatus {
    Pending,
    InProgress,
    Blocked,
    Done,
    Deferred,
    Cancelled,
}

impl TodoStatus {
    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        match self {
            Self::Pending => matches!(
                next,
                Self::InProgress | Self::Blocked | Self::Done | Self::Deferred | Self::Cancelled
            ),
            Self::InProgress => matches!(
                next,
                Self::Pending | Self::Blocked | Self::Done | Self::Deferred | Self::Cancelled
            ),
            Self::Blocked => matches!(
                next,
                Self::Pending | Self::InProgress | Self::Deferred | Self::Cancelled
            ),
            Self::Deferred => matches!(next, Self::Pending | Self::InProgress | Self::Cancelled),
            Self::Done | Self::Cancelled => matches!(next, Self::Pending),
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

impl fmt::Display for TodoStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Pending => "待处理",
            Self::InProgress => "进行中",
            Self::Blocked => "已阻塞",
            Self::Done => "已完成",
            Self::Deferred => "已延后",
            Self::Cancelled => "已取消",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TodoPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl fmt::Display for TodoPriority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Low => "低",
            Self::Normal => "中",
            Self::High => "高",
            Self::Critical => "紧急",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixTodoItem {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub assignee: Option<String>,
    pub pin_id: Option<u64>,
    pub track_ids: BTreeSet<u64>,
    pub depends_on: BTreeSet<u64>,
    pub status: TodoStatus,
    pub priority: TodoPriority,
    pub tags: BTreeSet<String>,
    pub due_epoch_sec: Option<u64>,
    pub completed_at_epoch_sec: Option<u64>,
    pub created_at_epoch_sec: u64,
    pub updated_at_epoch_sec: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffSubject {
    TrackGain,
    PluginParam,
    AutomationCurve,
    Routing,
    ArrangementClip,
    TempoMap,
    MasterBus,
    ExportSpec,
}

impl fmt::Display for DiffSubject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::TrackGain => "音轨增益",
            Self::PluginParam => "插件参数",
            Self::AutomationCurve => "自动化包络",
            Self::Routing => "信号路由",
            Self::ArrangementClip => "编曲片段",
            Self::TempoMap => "速度映射",
            Self::MasterBus => "母带总线",
            Self::ExportSpec => "导出规格",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffChangeKind {
    Added,
    Removed,
    Modified,
    Reverted,
}

impl fmt::Display for DiffChangeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Added => "新增",
            Self::Removed => "移除",
            Self::Modified => "修改",
            Self::Reverted => "回退",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionDiffAnnotation {
    pub id: u64,
    pub base_version: u64,
    pub target_version: u64,
    pub subject: DiffSubject,
    pub change_kind: DiffChangeKind,
    pub target_label: String,
    pub before_summary: Option<String>,
    pub after_summary: Option<String>,
    pub rationale: String,
    pub author: String,
    pub pin_id: Option<u64>,
    pub linked_todo_ids: BTreeSet<u64>,
    pub acknowledged: bool,
    pub created_at_epoch_sec: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotebookFilter {
    pub category: Option<PinCategory>,
    pub min_severity: Option<PinSeverity>,
    pub track_id: Option<u64>,
    pub required_tags: BTreeSet<String>,
    pub include_resolved: bool,
    pub include_archived: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinTimelineEntry {
    pub pin_id: u64,
    pub position_ms: u64,
    pub end_position_ms: u64,
    pub formatted_position: String,
    pub title: String,
    pub category: PinCategory,
    pub severity: PinSeverity,
    pub resolved: bool,
    pub open_todo_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotebookSummary {
    pub project_name: String,
    pub total_pins: usize,
    pub open_pins: usize,
    pub resolved_pins: usize,
    pub archived_pins: usize,
    pub pins_by_severity: BTreeMap<PinSeverity, usize>,
    pub total_todos: usize,
    pub todos_by_status: BTreeMap<TodoStatus, usize>,
    pub todo_completion_bps: u16,
    pub total_annotations: usize,
    pub unacknowledged_annotations: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffReport {
    pub base_version: u64,
    pub target_version: u64,
    pub total_annotations: usize,
    pub unacknowledged_count: usize,
    pub by_subject: BTreeMap<DiffSubject, usize>,
    pub by_change_kind: BTreeMap<DiffChangeKind, usize>,
    pub annotation_ids: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewPinRequest {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub author: String,
    pub anchor: TimestampAnchor,
    pub track_ids: BTreeSet<u64>,
    pub category: PinCategory,
    pub severity: PinSeverity,
    pub tags: BTreeSet<String>,
    pub created_at_epoch_sec: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTodoRequest {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub assignee: Option<String>,
    pub pin_id: Option<u64>,
    pub track_ids: BTreeSet<u64>,
    pub depends_on: BTreeSet<u64>,
    pub priority: TodoPriority,
    pub tags: BTreeSet<String>,
    pub due_epoch_sec: Option<u64>,
    pub created_at_epoch_sec: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewAnnotationRequest {
    pub id: u64,
    pub base_version: u64,
    pub target_version: u64,
    pub subject: DiffSubject,
    pub change_kind: DiffChangeKind,
    pub target_label: String,
    pub before_summary: Option<String>,
    pub after_summary: Option<String>,
    pub rationale: String,
    pub author: String,
    pub pin_id: Option<u64>,
    pub linked_todo_ids: BTreeSet<u64>,
    pub created_at_epoch_sec: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionNotesNotebook {
    project_name: String,
    pins: BTreeMap<u64, TimestampPin>,
    todos: BTreeMap<u64, MixTodoItem>,
    annotations: BTreeMap<u64, VersionDiffAnnotation>,
}

impl SessionNotesNotebook {
    pub fn new(project_name: impl Into<String>) -> Result<Self, SessionNotesError> {
        let project_name =
            validate_required_text("工程名称", project_name.into(), MAX_PROJECT_NAME_LEN)?;
        Ok(Self {
            project_name,
            pins: BTreeMap::new(),
            todos: BTreeMap::new(),
            annotations: BTreeMap::new(),
        })
    }

    pub fn project_name(&self) -> &str {
        &self.project_name
    }

    pub fn add_pin(&mut self, request: NewPinRequest) -> Result<u64, SessionNotesError> {
        if self.pins.contains_key(&request.id) {
            return Err(SessionNotesError::DuplicatePinId { pin_id: request.id });
        }
        let title = validate_required_text("锚点标题", request.title, MAX_TITLE_LEN)?;
        let body = validate_optional_body("锚点正文", request.body, MAX_BODY_LEN)?;
        let author = validate_required_text("作者", request.author, MAX_AUTHOR_LEN)?;
        let tags = validate_tags(request.tags)?;
        let pin = TimestampPin {
            id: request.id,
            title,
            body,
            author,
            anchor: request.anchor,
            track_ids: request.track_ids,
            category: request.category,
            severity: request.severity,
            tags,
            resolved: false,
            archived: false,
            created_at_epoch_sec: request.created_at_epoch_sec,
            updated_at_epoch_sec: request.created_at_epoch_sec,
            revision: 1,
        };
        let pin_id = pin.id;
        self.pins.insert(pin_id, pin);
        Ok(pin_id)
    }

    pub fn get_pin(&self, pin_id: u64) -> Option<&TimestampPin> {
        self.pins.get(&pin_id)
    }

    pub fn update_pin_anchor(
        &mut self,
        pin_id: u64,
        anchor: TimestampAnchor,
        updated_at_epoch_sec: u64,
    ) -> Result<(), SessionNotesError> {
        let pin = self
            .pins
            .get_mut(&pin_id)
            .ok_or(SessionNotesError::PinNotFound { pin_id })?;
        pin.anchor = anchor;
        pin.updated_at_epoch_sec = updated_at_epoch_sec;
        pin.revision = pin.revision.saturating_add(1);
        Ok(())
    }

    pub fn resolve_pin(
        &mut self,
        pin_id: u64,
        resolved: bool,
        updated_at_epoch_sec: u64,
    ) -> Result<(), SessionNotesError> {
        let pin = self
            .pins
            .get_mut(&pin_id)
            .ok_or(SessionNotesError::PinNotFound { pin_id })?;
        pin.resolved = resolved;
        pin.updated_at_epoch_sec = updated_at_epoch_sec;
        pin.revision = pin.revision.saturating_add(1);
        Ok(())
    }

    pub fn archive_pin(
        &mut self,
        pin_id: u64,
        updated_at_epoch_sec: u64,
    ) -> Result<(), SessionNotesError> {
        let pin = self
            .pins
            .get_mut(&pin_id)
            .ok_or(SessionNotesError::PinNotFound { pin_id })?;
        pin.archived = true;
        pin.updated_at_epoch_sec = updated_at_epoch_sec;
        pin.revision = pin.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_todo(&mut self, request: NewTodoRequest) -> Result<u64, SessionNotesError> {
        if self.todos.contains_key(&request.id) {
            return Err(SessionNotesError::DuplicateTodoId {
                todo_id: request.id,
            });
        }
        let title = validate_required_text("待办标题", request.title, MAX_TITLE_LEN)?;
        let detail = validate_optional_body("待办详情", request.detail, MAX_BODY_LEN)?;
        let assignee = validate_optional_text("负责人", request.assignee, MAX_AUTHOR_LEN)?;
        let tags = validate_tags(request.tags)?;
        if let Some(pin_id) = request.pin_id
            && !self.pins.contains_key(&pin_id)
        {
            return Err(SessionNotesError::PinNotFound { pin_id });
        }
        for &dep_id in &request.depends_on {
            if dep_id == request.id {
                return Err(SessionNotesError::SelfDependency {
                    todo_id: request.id,
                });
            }
            if !self.todos.contains_key(&dep_id) {
                return Err(SessionNotesError::TodoNotFound { todo_id: dep_id });
            }
        }
        let todo = MixTodoItem {
            id: request.id,
            title,
            detail,
            assignee,
            pin_id: request.pin_id,
            track_ids: request.track_ids,
            depends_on: request.depends_on,
            status: TodoStatus::Pending,
            priority: request.priority,
            tags,
            due_epoch_sec: request.due_epoch_sec,
            completed_at_epoch_sec: None,
            created_at_epoch_sec: request.created_at_epoch_sec,
            updated_at_epoch_sec: request.created_at_epoch_sec,
        };
        let todo_id = todo.id;
        self.todos.insert(todo_id, todo);
        Ok(todo_id)
    }

    pub fn get_todo(&self, todo_id: u64) -> Option<&MixTodoItem> {
        self.todos.get(&todo_id)
    }

    pub fn add_todo_dependency(
        &mut self,
        todo_id: u64,
        depends_on: u64,
        updated_at_epoch_sec: u64,
    ) -> Result<(), SessionNotesError> {
        if !self.todos.contains_key(&todo_id) {
            return Err(SessionNotesError::TodoNotFound { todo_id });
        }
        if !self.todos.contains_key(&depends_on) {
            return Err(SessionNotesError::TodoNotFound {
                todo_id: depends_on,
            });
        }
        if todo_id == depends_on {
            return Err(SessionNotesError::SelfDependency { todo_id });
        }
        if self.can_reach_dependency(depends_on, todo_id) {
            return Err(SessionNotesError::DependencyCycle {
                todo_id,
                depends_on,
            });
        }
        if let Some(item) = self.todos.get_mut(&todo_id) {
            item.depends_on.insert(depends_on);
            item.updated_at_epoch_sec = updated_at_epoch_sec;
        }
        Ok(())
    }

    pub fn transition_todo_status(
        &mut self,
        todo_id: u64,
        next_status: TodoStatus,
        now_epoch_sec: u64,
    ) -> Result<(), SessionNotesError> {
        let current_status = self
            .todos
            .get(&todo_id)
            .ok_or(SessionNotesError::TodoNotFound { todo_id })?
            .status;
        if !current_status.can_transition_to(next_status) {
            return Err(SessionNotesError::InvalidStatusTransition {
                todo_id,
                from: current_status,
                to: next_status,
            });
        }
        if next_status == TodoStatus::Done {
            let blockers = self.open_blockers_for(todo_id);
            if !blockers.is_empty() {
                return Err(SessionNotesError::BlockedByOpenDependencies { todo_id, blockers });
            }
        }
        if let Some(item) = self.todos.get_mut(&todo_id) {
            item.status = next_status;
            item.updated_at_epoch_sec = now_epoch_sec;
            item.completed_at_epoch_sec = if next_status == TodoStatus::Done {
                Some(now_epoch_sec)
            } else {
                None
            };
        }
        Ok(())
    }

    pub fn add_diff_annotation(
        &mut self,
        request: NewAnnotationRequest,
    ) -> Result<u64, SessionNotesError> {
        if self.annotations.contains_key(&request.id) {
            return Err(SessionNotesError::DuplicateAnnotationId {
                annotation_id: request.id,
            });
        }
        if request.base_version >= request.target_version {
            return Err(SessionNotesError::InvalidSnapshotPair {
                base_version: request.base_version,
                target_version: request.target_version,
            });
        }
        let target_label = validate_required_text("变更对象", request.target_label, MAX_LABEL_LEN)?;
        let before_summary =
            validate_optional_text("变更前摘要", request.before_summary, MAX_SUMMARY_LEN)?;
        let after_summary =
            validate_optional_text("变更后摘要", request.after_summary, MAX_SUMMARY_LEN)?;
        let rationale = validate_required_text("变更说明", request.rationale, MAX_BODY_LEN)?;
        let author = validate_required_text("作者", request.author, MAX_AUTHOR_LEN)?;
        if let Some(pin_id) = request.pin_id
            && !self.pins.contains_key(&pin_id)
        {
            return Err(SessionNotesError::PinNotFound { pin_id });
        }
        for &todo_id in &request.linked_todo_ids {
            if !self.todos.contains_key(&todo_id) {
                return Err(SessionNotesError::TodoNotFound { todo_id });
            }
        }
        let annotation = VersionDiffAnnotation {
            id: request.id,
            base_version: request.base_version,
            target_version: request.target_version,
            subject: request.subject,
            change_kind: request.change_kind,
            target_label,
            before_summary,
            after_summary,
            rationale,
            author,
            pin_id: request.pin_id,
            linked_todo_ids: request.linked_todo_ids,
            acknowledged: false,
            created_at_epoch_sec: request.created_at_epoch_sec,
        };
        let annotation_id = annotation.id;
        self.annotations.insert(annotation_id, annotation);
        Ok(annotation_id)
    }

    pub fn get_annotation(&self, annotation_id: u64) -> Option<&VersionDiffAnnotation> {
        self.annotations.get(&annotation_id)
    }

    pub fn acknowledge_annotation(
        &mut self,
        annotation_id: u64,
        acknowledged: bool,
    ) -> Result<(), SessionNotesError> {
        let annotation = self
            .annotations
            .get_mut(&annotation_id)
            .ok_or(SessionNotesError::AnnotationNotFound { annotation_id })?;
        annotation.acknowledged = acknowledged;
        Ok(())
    }

    pub fn pins_in_time_range(
        &self,
        start_ms: u64,
        end_ms: u64,
        include_archived: bool,
    ) -> Vec<&TimestampPin> {
        let (low, high) = if start_ms <= end_ms {
            (start_ms, end_ms)
        } else {
            (end_ms, start_ms)
        };
        let mut matched: Vec<&TimestampPin> = self
            .pins
            .values()
            .filter(|pin| include_archived || !pin.archived)
            .filter(|pin| pin.anchor.position_ms() <= high && pin.anchor.end_position_ms() >= low)
            .collect();
        matched.sort_by_key(|pin| (pin.anchor.position_ms(), pin.id));
        matched
    }

    pub fn pins_for_track(&self, track_id: u64) -> Vec<&TimestampPin> {
        let mut matched: Vec<&TimestampPin> = self
            .pins
            .values()
            .filter(|pin| pin.track_ids.contains(&track_id))
            .collect();
        matched.sort_by_key(|pin| (pin.anchor.position_ms(), pin.id));
        matched
    }

    pub fn search_pins(&self, filter: &NotebookFilter) -> Vec<&TimestampPin> {
        let mut matched: Vec<&TimestampPin> = self
            .pins
            .values()
            .filter(|pin| filter.include_archived || !pin.archived)
            .filter(|pin| filter.include_resolved || !pin.resolved)
            .filter(|pin| match filter.category {
                Some(category) => pin.category == category,
                None => true,
            })
            .filter(|pin| match filter.min_severity {
                Some(min_sev) => pin.severity >= min_sev,
                None => true,
            })
            .filter(|pin| match filter.track_id {
                Some(track_id) => pin.track_ids.contains(&track_id),
                None => true,
            })
            .filter(|pin| filter.required_tags.is_subset(&pin.tags))
            .collect();
        matched.sort_by_key(|pin| (pin.anchor.position_ms(), pin.id));
        matched
    }

    pub fn todos_by_status(&self, status: TodoStatus) -> Vec<&MixTodoItem> {
        self.todos
            .values()
            .filter(|todo| todo.status == status)
            .collect()
    }

    pub fn todos_for_pin(&self, pin_id: u64) -> Vec<&MixTodoItem> {
        self.todos
            .values()
            .filter(|todo| todo.pin_id == Some(pin_id))
            .collect()
    }

    pub fn ready_todos(&self) -> Vec<&MixTodoItem> {
        let mut ready: Vec<&MixTodoItem> = self
            .todos
            .values()
            .filter(|todo| todo.status == TodoStatus::Pending)
            .filter(|todo| self.open_blockers_for(todo.id).is_empty())
            .collect();
        ready.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        ready
    }

    pub fn annotations_for_version_pair(
        &self,
        base_version: u64,
        target_version: u64,
    ) -> Vec<&VersionDiffAnnotation> {
        self.annotations
            .values()
            .filter(|ann| ann.base_version == base_version && ann.target_version == target_version)
            .collect()
    }

    pub fn unacknowledged_annotations(&self) -> Vec<&VersionDiffAnnotation> {
        self.annotations
            .values()
            .filter(|ann| !ann.acknowledged)
            .collect()
    }

    pub fn build_timeline(&self) -> Vec<PinTimelineEntry> {
        let mut open_todo_counts: BTreeMap<u64, usize> = BTreeMap::new();
        for todo in self.todos.values() {
            if !todo.status.is_terminal()
                && let Some(pin_id) = todo.pin_id
            {
                *open_todo_counts.entry(pin_id).or_insert(0) += 1;
            }
        }
        let mut entries: Vec<PinTimelineEntry> = self
            .pins
            .values()
            .filter(|pin| !pin.archived)
            .map(|pin| PinTimelineEntry {
                pin_id: pin.id,
                position_ms: pin.anchor.position_ms(),
                end_position_ms: pin.anchor.end_position_ms(),
                formatted_position: pin.anchor.format_mmss_ms(),
                title: pin.title.clone(),
                category: pin.category,
                severity: pin.severity,
                resolved: pin.resolved,
                open_todo_count: open_todo_counts.get(&pin.id).copied().unwrap_or(0),
            })
            .collect();
        entries.sort_by_key(|entry| (entry.position_ms, entry.pin_id));
        entries
    }

    pub fn build_summary(&self) -> NotebookSummary {
        let mut open_pins = 0usize;
        let mut resolved_pins = 0usize;
        let mut archived_pins = 0usize;
        let mut pins_by_severity: BTreeMap<PinSeverity, usize> = BTreeMap::new();
        for pin in self.pins.values() {
            *pins_by_severity.entry(pin.severity).or_insert(0) += 1;
            if pin.archived {
                archived_pins += 1;
            } else if pin.resolved {
                resolved_pins += 1;
            } else {
                open_pins += 1;
            }
        }

        let mut todos_by_status: BTreeMap<TodoStatus, usize> = BTreeMap::new();
        let mut done_todos = 0usize;
        for todo in self.todos.values() {
            *todos_by_status.entry(todo.status).or_insert(0) += 1;
            if todo.status == TodoStatus::Done {
                done_todos += 1;
            }
        }
        let total_todos = self.todos.len();
        let todo_completion_bps = if total_todos == 0 {
            0
        } else {
            ((done_todos as u64 * 10_000) / total_todos as u64) as u16
        };

        let unacknowledged_annotations = self
            .annotations
            .values()
            .filter(|ann| !ann.acknowledged)
            .count();

        NotebookSummary {
            project_name: self.project_name.clone(),
            total_pins: self.pins.len(),
            open_pins,
            resolved_pins,
            archived_pins,
            pins_by_severity,
            total_todos,
            todos_by_status,
            todo_completion_bps,
            total_annotations: self.annotations.len(),
            unacknowledged_annotations,
        }
    }

    pub fn build_diff_report(
        &self,
        base_version: u64,
        target_version: u64,
    ) -> Result<DiffReport, SessionNotesError> {
        if base_version >= target_version {
            return Err(SessionNotesError::InvalidSnapshotPair {
                base_version,
                target_version,
            });
        }
        let mut by_subject: BTreeMap<DiffSubject, usize> = BTreeMap::new();
        let mut by_change_kind: BTreeMap<DiffChangeKind, usize> = BTreeMap::new();
        let mut unacknowledged_count = 0usize;
        let mut annotation_ids = Vec::new();
        for ann in self.annotations_for_version_pair(base_version, target_version) {
            *by_subject.entry(ann.subject).or_insert(0) += 1;
            *by_change_kind.entry(ann.change_kind).or_insert(0) += 1;
            if !ann.acknowledged {
                unacknowledged_count += 1;
            }
            annotation_ids.push(ann.id);
        }
        Ok(DiffReport {
            base_version,
            target_version,
            total_annotations: annotation_ids.len(),
            unacknowledged_count,
            by_subject,
            by_change_kind,
            annotation_ids,
        })
    }

    fn open_blockers_for(&self, todo_id: u64) -> BTreeSet<u64> {
        let mut blockers = BTreeSet::new();
        if let Some(todo) = self.todos.get(&todo_id) {
            for &dep_id in &todo.depends_on {
                if let Some(dep) = self.todos.get(&dep_id)
                    && !dep.status.is_terminal()
                {
                    blockers.insert(dep_id);
                }
            }
        }
        blockers
    }

    fn can_reach_dependency(&self, start: u64, target: u64) -> bool {
        let mut visited = BTreeSet::new();
        let mut stack = vec![start];
        while let Some(current) = stack.pop() {
            if current == target {
                return true;
            }
            if !visited.insert(current) {
                continue;
            }
            if let Some(item) = self.todos.get(&current) {
                for &dep in &item.depends_on {
                    if !visited.contains(&dep) {
                        stack.push(dep);
                    }
                }
            }
        }
        false
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SessionNotesError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SessionNotesError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn sample_to_ms(sample_frame: u64, sample_rate_hz: u32) -> u64 {
    ((sample_frame as u128 * 1_000) / sample_rate_hz as u128) as u64
}

fn apply_sample_offset(base: u64, delta: i64) -> Result<u64, SessionNotesError> {
    if delta >= 0 {
        base.checked_add(delta as u64)
            .ok_or(SessionNotesError::SamplePositionOverflow)
    } else {
        base.checked_sub(delta.unsigned_abs())
            .ok_or(SessionNotesError::SamplePositionOverflow)
    }
}

fn validate_required_text(
    field: &'static str,
    value: String,
    max: usize,
) -> Result<String, SessionNotesError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(SessionNotesError::EmptyField { field });
    }
    let char_len = trimmed.chars().count();
    if char_len > max {
        return Err(SessionNotesError::TextTooLong {
            field,
            len: char_len,
            max,
        });
    }
    Ok(trimmed.to_string())
}

fn validate_optional_body(
    field: &'static str,
    value: String,
    max: usize,
) -> Result<String, SessionNotesError> {
    let trimmed = value.trim();
    let char_len = trimmed.chars().count();
    if char_len > max {
        return Err(SessionNotesError::TextTooLong {
            field,
            len: char_len,
            max,
        });
    }
    Ok(trimmed.to_string())
}

fn validate_optional_text(
    field: &'static str,
    value: Option<String>,
    max: usize,
) -> Result<Option<String>, SessionNotesError> {
    match value {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                let char_len = trimmed.chars().count();
                if char_len > max {
                    return Err(SessionNotesError::TextTooLong {
                        field,
                        len: char_len,
                        max,
                    });
                }
                Ok(Some(trimmed.to_string()))
            }
        }
        None => Ok(None),
    }
}

fn validate_tags(tags: BTreeSet<String>) -> Result<BTreeSet<String>, SessionNotesError> {
    if tags.len() > MAX_TAGS_PER_ITEM {
        return Err(SessionNotesError::TagLimitExceeded {
            max: MAX_TAGS_PER_ITEM,
        });
    }
    let mut normalized = BTreeSet::new();
    for tag in tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
            return Err(SessionNotesError::InvalidTag { tag });
        }
        let char_len = trimmed.chars().count();
        if char_len > MAX_TAG_LEN {
            return Err(SessionNotesError::TextTooLong {
                field: "标签",
                len: char_len,
                max: MAX_TAG_LEN,
            });
        }
        normalized.insert(trimmed.to_string());
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests;
