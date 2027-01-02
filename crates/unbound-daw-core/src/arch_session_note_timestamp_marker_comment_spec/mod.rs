use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_ID_CHARS: usize = 64;
const MAX_TITLE_CHARS: usize = 160;
const MAX_BODY_CHARS: usize = 4000;
const MAX_REASON_CHARS: usize = 500;
const MAX_TAGS: usize = 12;
const MAX_MENTIONS: usize = 16;
const MAX_COLLABORATORS: usize = 128;
const MAX_MARKERS: usize = 2000;
const MAX_THREADS: usize = 2000;
const MAX_COMMENTS_PER_THREAD: usize = 500;
const MAX_REPLY_DEPTH: usize = 6;
const MAX_DURATION_MS: u64 = 86_400_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionNoteError {
    EmptyField(&'static str),
    FieldTooLong(&'static str, usize, usize),
    InvalidIdentifier(&'static str, String),
    InvalidTimestamp(String),
    InvalidTimeRange(u64, u64),
    InvalidFrameRate(u32, u32),
    InvalidTimecode(String),
    InvalidColorHex(String),
    InvalidTag(String),
    CollaboratorNotFound(String),
    CollaboratorDuplicate(String),
    CollaboratorInactive(String),
    InsufficientPermission(String, String),
    MarkerNotFound(String),
    MarkerDuplicate(String),
    MarkerLocked(String),
    ThreadNotFound(String),
    ThreadDuplicate(String),
    ThreadArchived(String),
    CommentNotFound(String),
    CommentDuplicate(String),
    CommentDeleted(String),
    InvalidReplyParent(String),
    ReplyDepthExceeded(usize, usize),
    InvalidTransition(String, String, String),
    MissingReason,
    UnresolvedMentions(Vec<String>),
    LimitExceeded(&'static str, usize),
    RevisionConflict(u64, u64),
    CycleDetected(String, String),
    DuplicateReaction(String, String),
    SnapshotMismatch(String),
}

impl fmt::Display for SessionNoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(k) => write!(f, "字段不能为空：{}", k),
            Self::FieldTooLong(k, n, m) => write!(f, "字段超出长度上限：{}（{}/{}）", k, n, m),
            Self::InvalidIdentifier(k, v) => write!(f, "标识符格式无效：{} = {}", k, v),
            Self::InvalidTimestamp(s) => write!(f, "时间戳无效：{}", s),
            Self::InvalidTimeRange(a, b) => write!(f, "时间范围无效：{}ms > {}ms", a, b),
            Self::InvalidFrameRate(n, d) => write!(f, "帧率无效：{}/{}", n, d),
            Self::InvalidTimecode(s) => write!(f, "时间码格式无效：{}", s),
            Self::InvalidColorHex(s) => write!(f, "颜色格式无效：{}", s),
            Self::InvalidTag(s) => write!(f, "标签格式无效：{}", s),
            Self::CollaboratorNotFound(id) => write!(f, "未找到协作成员：{}", id),
            Self::CollaboratorDuplicate(id) => write!(f, "协作成员已存在：{}", id),
            Self::CollaboratorInactive(id) => write!(f, "协作成员已停用：{}", id),
            Self::InsufficientPermission(a, r) => write!(f, "权限不足：{} 需要 {}", a, r),
            Self::MarkerNotFound(id) => write!(f, "未找到时间码标记：{}", id),
            Self::MarkerDuplicate(id) => write!(f, "时间码标记已存在：{}", id),
            Self::MarkerLocked(id) => write!(f, "时间码标记已锁定：{}", id),
            Self::ThreadNotFound(id) => write!(f, "未找到评论线程：{}", id),
            Self::ThreadDuplicate(id) => write!(f, "评论线程已存在：{}", id),
            Self::ThreadArchived(id) => write!(f, "评论线程已归档：{}", id),
            Self::CommentNotFound(id) => write!(f, "未找到评论：{}", id),
            Self::CommentDuplicate(id) => write!(f, "评论已存在：{}", id),
            Self::CommentDeleted(id) => write!(f, "评论已删除：{}", id),
            Self::InvalidReplyParent(id) => write!(f, "回复父评论无效：{}", id),
            Self::ReplyDepthExceeded(d, m) => write!(f, "回复层级超限：{}/{}", d, m),
            Self::InvalidTransition(a, b, r) => write!(f, "非法状态流转：{} -> {}（{}）", a, b, r),
            Self::MissingReason => write!(f, "该状态流转必须填写原因"),
            Self::UnresolvedMentions(ids) => write!(f, "未注册的提及成员：{}", ids.join("、")),
            Self::LimitExceeded(k, m) => write!(f, "超出上限：{}（{}）", k, m),
            Self::RevisionConflict(e, a) => write!(f, "版本冲突：期望 {}，实际 {}", e, a),
            Self::CycleDetected(a, b) => write!(f, "检测到循环关联：{} -> {}", a, b),
            Self::DuplicateReaction(c, k) => write!(f, "重复表态：{} / {}", c, k),
            Self::SnapshotMismatch(s) => write!(f, "快照不匹配：{}", s),
        }
    }
}

impl std::error::Error for SessionNoteError {}

pub type SpecResult<T> = Result<T, SessionNoteError>;

fn check_id(field: &'static str, v: &str) -> SpecResult<()> {
    let t = v.trim();
    if t.is_empty() {
        return Err(SessionNoteError::EmptyField(field));
    }
    let len = v.chars().count();
    if len > MAX_ID_CHARS {
        return Err(SessionNoteError::FieldTooLong(field, len, MAX_ID_CHARS));
    }
    if v != t
        || !v
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(SessionNoteError::InvalidIdentifier(field, v.to_string()));
    }
    Ok(())
}

fn check_text(field: &'static str, v: &str, max: usize) -> SpecResult<()> {
    if v.trim().is_empty() {
        return Err(SessionNoteError::EmptyField(field));
    }
    let len = v.chars().count();
    if len > max {
        return Err(SessionNoteError::FieldTooLong(field, len, max));
    }
    Ok(())
}

fn check_hex(hex: &str) -> SpecResult<()> {
    let b = hex.as_bytes();
    if b.len() != 7 || b[0] != b'#' || !b[1..].iter().all(|c| c.is_ascii_hexdigit()) {
        return Err(SessionNoteError::InvalidColorHex(hex.to_string()));
    }
    Ok(())
}

fn check_tags(tags: &[String]) -> SpecResult<BTreeSet<String>> {
    if tags.len() > MAX_TAGS {
        return Err(SessionNoteError::LimitExceeded("标签", MAX_TAGS));
    }
    let mut set = BTreeSet::new();
    for tag in tags {
        let t = tag.trim();
        if t.is_empty() || tag != t || t.chars().count() > 32 || t.contains([',', '\n', '\r']) {
            return Err(SessionNoteError::InvalidTag(tag.to_string()));
        }
        set.insert(t.to_lowercase());
    }
    Ok(set)
}

fn fnv1a(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(1_099_511_628_211);
    }
    h
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FrameRate {
    pub num: u32,
    pub den: u32,
    pub drop_frame: bool,
}

impl FrameRate {
    pub fn fps_24() -> Self {
        Self {
            num: 24,
            den: 1,
            drop_frame: false,
        }
    }
    pub fn fps_29_97_df() -> Self {
        Self {
            num: 30_000,
            den: 1_001,
            drop_frame: true,
        }
    }
    pub fn custom(num: u32, den: u32, drop_frame: bool) -> SpecResult<Self> {
        let r = Self {
            num,
            den,
            drop_frame,
        };
        r.validate()?;
        Ok(r)
    }
    pub fn nominal_fps(&self) -> u32 {
        if self.den == 0 {
            0
        } else {
            (self.num + self.den / 2) / self.den
        }
    }
    pub fn drop_per_min(&self) -> u64 {
        if !self.drop_frame {
            0
        } else if self.nominal_fps() == 60 {
            4
        } else {
            2
        }
    }
    pub fn validate(&self) -> SpecResult<()> {
        let n = self.nominal_fps();
        if self.num == 0
            || self.den == 0
            || n == 0
            || n > 240
            || (self.drop_frame && n != 30 && n != 60)
        {
            return Err(SessionNoteError::InvalidFrameRate(self.num, self.den));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn from_millis(ms: u64, rate: FrameRate) -> SpecResult<Self> {
        rate.validate()?;
        if ms > MAX_DURATION_MS {
            return Err(SessionNoteError::InvalidTimestamp(format!(
                "超出上限：{}ms",
                ms
            )));
        }
        let nom = u64::from(rate.nominal_fps());
        let total = ((ms as u128) * (rate.num as u128) / ((rate.den as u128) * 1000)) as u64;
        let adj = if rate.drop_frame {
            let d = rate.drop_per_min();
            let fpm = nom * 60 - d;
            let fp10 = fpm * 10 + d;
            let (blk, rem) = (total / fp10, total % fp10);
            let extra = if rem < d { 0 } else { (rem - d) / fpm };
            total + d * 9 * blk + d * extra
        } else {
            total
        };
        let sec = adj / nom;
        Ok(Self {
            hours: (sec / 3600) as u8,
            minutes: ((sec / 60) % 60) as u8,
            seconds: (sec % 60) as u8,
            frames: (adj % nom) as u8,
            drop_frame: rate.drop_frame,
        })
    }

    pub fn to_millis(&self, rate: FrameRate) -> SpecResult<u64> {
        rate.validate()?;
        let nom = u64::from(rate.nominal_fps());
        if self.minutes >= 60 || self.seconds >= 60 || u64::from(self.frames) >= nom {
            return Err(SessionNoteError::InvalidTimecode(self.format_canonical()));
        }
        let d = rate.drop_per_min();
        if rate.drop_frame
            && self.seconds == 0
            && (self.minutes % 10 != 0)
            && u64::from(self.frames) < d
        {
            return Err(SessionNoteError::InvalidTimecode(self.format_canonical()));
        }
        let mins = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let raw = mins * 60 * nom + u64::from(self.seconds) * nom + u64::from(self.frames);
        let actual = if rate.drop_frame {
            raw.saturating_sub(d * (mins - mins / 10))
        } else {
            raw
        };
        Ok(((actual as u128) * (rate.den as u128) * 1000 / (rate.num as u128)) as u64)
    }

    pub fn to_samples(&self, sample_rate_hz: u32, rate: FrameRate) -> SpecResult<u64> {
        if sample_rate_hz == 0 {
            return Err(SessionNoteError::InvalidTimestamp(
                "采样率不能为0".to_string(),
            ));
        }
        Ok(((self.to_millis(rate)? as u128) * (sample_rate_hz as u128) / 1000) as u64)
    }

    pub fn parse(input: &str, rate: FrameRate) -> SpecResult<Self> {
        rate.validate()?;
        let s = input.trim();
        let df = s.contains(';');
        if df != rate.drop_frame {
            return Err(SessionNoteError::InvalidTimecode(s.to_string()));
        }
        let normalized = s.replace(';', ":");
        let parts: Vec<&str> = normalized.split(':').collect();
        if parts.len() != 4 {
            return Err(SessionNoteError::InvalidTimecode(s.to_string()));
        }
        let p = |x: &str| {
            x.parse::<u8>()
                .map_err(|_| SessionNoteError::InvalidTimecode(s.to_string()))
        };
        let tc = Self {
            hours: p(parts[0])?,
            minutes: p(parts[1])?,
            seconds: p(parts[2])?,
            frames: p(parts[3])?,
            drop_frame: df,
        };
        let _ = tc.to_millis(rate)?;
        Ok(tc)
    }

    pub fn format_canonical(&self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorTarget {
    TimelinePoint,
    TimelineRange,
    MasterOutput,
}

impl AnchorTarget {
    pub fn validate(&self) -> SpecResult<()> {
        match self {
            Self::TimelinePoint | Self::TimelineRange | Self::MasterOutput => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimestampAnchor {
    pub start_ms: u64,
    pub end_ms: u64,
    pub frame_rate: FrameRate,
    pub sample_offset: u64,
    pub target: AnchorTarget,
}

impl TimestampAnchor {
    pub fn new_range(
        start_ms: u64,
        end_ms: u64,
        frame_rate: FrameRate,
        sample_rate_hz: u32,
        target: AnchorTarget,
    ) -> SpecResult<Self> {
        let a = Self {
            start_ms,
            end_ms,
            frame_rate,
            sample_offset: ((start_ms as u128) * (sample_rate_hz as u128) / 1000) as u64,
            target,
        };
        a.validate()?;
        Ok(a)
    }

    pub fn validate(&self) -> SpecResult<()> {
        self.frame_rate.validate()?;
        self.target.validate()?;
        if self.start_ms > MAX_DURATION_MS || self.end_ms > MAX_DURATION_MS {
            return Err(SessionNoteError::InvalidTimestamp(
                "锚点超出工程最大时长".to_string(),
            ));
        }
        if self.start_ms > self.end_ms {
            return Err(SessionNoteError::InvalidTimeRange(
                self.start_ms,
                self.end_ms,
            ));
        }
        Ok(())
    }

    pub fn duration_ms(&self) -> u64 {
        self.end_ms.saturating_sub(self.start_ms)
    }
    pub fn contains_ms(&self, ms: u64) -> bool {
        ms >= self.start_ms && ms <= self.end_ms
    }
    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_ms <= other.end_ms && other.start_ms <= self.end_ms
    }

    pub fn shift_by_ms(&self, delta_ms: i64, sr: u32) -> SpecResult<Self> {
        let calc = |base: u64| {
            if delta_ms >= 0 {
                base.saturating_add(delta_ms as u64)
            } else {
                base.saturating_sub(delta_ms.unsigned_abs())
            }
        };
        let start = calc(self.start_ms).min(MAX_DURATION_MS);
        let end = calc(self.end_ms).min(MAX_DURATION_MS).max(start);
        Self::new_range(start, end, self.frame_rate, sr, self.target.clone())
    }

    pub fn to_timecode_span(&self) -> SpecResult<String> {
        let s = SmpteTimecode::from_millis(self.start_ms, self.frame_rate)?.format_canonical();
        if self.end_ms > self.start_ms {
            let e = SmpteTimecode::from_millis(self.end_ms, self.frame_rate)?.format_canonical();
            Ok(format!("{} - {}", s, e))
        } else {
            Ok(s)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollaboratorRole {
    Owner,
    Producer,
    MixingEngineer,
    MasteringEngineer,
    Editor,
    Reviewer,
    GuestViewer,
}

impl CollaboratorRole {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Owner => "工程所有者",
            Self::Producer => "制作人",
            Self::MixingEngineer => "混音师",
            Self::MasteringEngineer => "母带师",
            Self::Editor => "剪辑师",
            Self::Reviewer => "审校员",
            Self::GuestViewer => "访客只读",
        }
    }
    pub fn can_manage(&self) -> bool {
        matches!(self, Self::Owner | Self::Producer)
    }
    pub fn can_write(&self) -> bool {
        !matches!(self, Self::GuestViewer)
    }
    pub fn can_lock(&self) -> bool {
        matches!(
            self,
            Self::Owner | Self::Producer | Self::MixingEngineer | Self::MasteringEngineer
        )
    }
    pub fn can_approve(&self) -> bool {
        matches!(
            self,
            Self::Owner | Self::Producer | Self::MasteringEngineer | Self::Reviewer
        )
    }
    pub fn can_archive(&self) -> bool {
        matches!(self, Self::Owner | Self::Producer | Self::MasteringEngineer)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collaborator {
    pub id: String,
    pub display_name: String,
    pub role: CollaboratorRole,
    pub color_hex: String,
    pub active: bool,
}

impl Collaborator {
    pub fn new(id: &str, name: &str, role: CollaboratorRole, color_hex: &str) -> SpecResult<Self> {
        check_id("成员ID", id)?;
        check_text("成员名称", name, MAX_TITLE_CHARS)?;
        check_hex(color_hex)?;
        Ok(Self {
            id: id.to_string(),
            display_name: name.to_string(),
            role,
            color_hex: color_hex.to_uppercase(),
            active: true,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    Note,
    MixRevision,
    EditFix,
    MasterCheck,
    DeliveryBlocker,
}

impl MarkerKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Note => "批注",
            Self::MixRevision => "混音修订",
            Self::EditFix => "剪辑修复",
            Self::MasterCheck => "母带复核",
            Self::DeliveryBlocker => "交付阻塞",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotePriority {
    Low,
    Normal,
    High,
    Critical,
}

impl NotePriority {
    pub fn weight(&self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Normal => 2,
            Self::High => 3,
            Self::Critical => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerState {
    Active,
    Locked,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimestampMarker {
    pub id: String,
    pub title: String,
    pub kind: MarkerKind,
    pub priority: NotePriority,
    pub state: MarkerState,
    pub anchor: TimestampAnchor,
    pub tags: BTreeSet<String>,
    pub author_id: String,
    pub revision: u64,
    pub linked_ids: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReviewStatus {
    Open,
    InReview,
    NeedsChanges,
    PendingVerification,
    Resolved,
    Approved,
    WontFix,
    Archived,
}

impl ReviewStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Open => "待处理",
            Self::InReview => "审校中",
            Self::NeedsChanges => "需修改",
            Self::PendingVerification => "待复核",
            Self::Resolved => "已解决",
            Self::Approved => "已通过",
            Self::WontFix => "不予修复",
            Self::Archived => "已归档",
        }
    }
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Open | Self::InReview | Self::NeedsChanges | Self::PendingVerification
        )
    }
    pub fn is_done(&self) -> bool {
        matches!(
            self,
            Self::Resolved | Self::Approved | Self::WontFix | Self::Archived
        )
    }
    pub fn allowed_targets(self) -> &'static [Self] {
        match self {
            Self::Open => &[
                Self::InReview,
                Self::NeedsChanges,
                Self::Resolved,
                Self::WontFix,
                Self::Archived,
            ],
            Self::InReview => &[
                Self::NeedsChanges,
                Self::PendingVerification,
                Self::Resolved,
                Self::Approved,
                Self::WontFix,
            ],
            Self::NeedsChanges => &[
                Self::InReview,
                Self::PendingVerification,
                Self::Resolved,
                Self::WontFix,
            ],
            Self::PendingVerification => &[
                Self::InReview,
                Self::NeedsChanges,
                Self::Resolved,
                Self::Approved,
            ],
            Self::Resolved => &[
                Self::PendingVerification,
                Self::Approved,
                Self::NeedsChanges,
                Self::Open,
                Self::Archived,
            ],
            Self::Approved => &[Self::Open, Self::Archived],
            Self::WontFix => &[Self::Open, Self::Archived],
            Self::Archived => &[Self::Open],
        }
    }
    pub fn check_transition(
        self,
        target: Self,
        role: CollaboratorRole,
        reason: &str,
    ) -> SpecResult<()> {
        if self == target {
            return Err(SessionNoteError::InvalidTransition(
                self.label_zh().to_string(),
                target.label_zh().to_string(),
                "状态未变化".to_string(),
            ));
        }
        if !role.can_write() {
            return Err(SessionNoteError::InsufficientPermission(
                role.label_zh().to_string(),
                "非访客角色".to_string(),
            ));
        }
        if !self.allowed_targets().contains(&target) {
            return Err(SessionNoteError::InvalidTransition(
                self.label_zh().to_string(),
                target.label_zh().to_string(),
                "不允许的路径".to_string(),
            ));
        }
        if target == Self::Approved && !role.can_approve() {
            return Err(SessionNoteError::InsufficientPermission(
                role.label_zh().to_string(),
                "审校通过".to_string(),
            ));
        }
        if target == Self::Archived && !role.can_archive() {
            return Err(SessionNoteError::InsufficientPermission(
                role.label_zh().to_string(),
                "归档".to_string(),
            ));
        }
        if self == Self::Approved && target == Self::Open && !role.can_manage() {
            return Err(SessionNoteError::InsufficientPermission(
                role.label_zh().to_string(),
                "重开已通过项".to_string(),
            ));
        }
        if (matches!(target, Self::NeedsChanges | Self::WontFix)
            || (self == Self::Approved && target == Self::Open))
            && reason.trim().is_empty()
        {
            return Err(SessionNoteError::MissingReason);
        }
        if reason.chars().count() > MAX_REASON_CHARS {
            return Err(SessionNoteError::FieldTooLong(
                "流转说明",
                reason.chars().count(),
                MAX_REASON_CHARS,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionRecord {
    pub from: ReviewStatus,
    pub to: ReviewStatus,
    pub actor_id: String,
    pub reason: String,
    pub timestamp_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentItem {
    pub id: String,
    pub parent_id: Option<String>,
    pub author_id: String,
    pub body: String,
    pub mentions: BTreeSet<String>,
    pub reactions: BTreeMap<String, BTreeSet<String>>,
    pub deleted: bool,
    pub created_at_ms: u64,
    pub edit_history: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyNode {
    pub comment_id: String,
    pub depth: usize,
    pub children: Vec<ReplyNode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentThread {
    pub id: String,
    pub marker_id: String,
    pub title: String,
    pub status: ReviewStatus,
    pub priority: NotePriority,
    pub assignee_id: Option<String>,
    pub comments: Vec<CommentItem>,
    pub history: Vec<TransitionRecord>,
    pub due_at_ms: Option<u64>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub revision: u64,
}

impl CommentThread {
    pub fn active_comment_count(&self) -> usize {
        self.comments.iter().filter(|c| !c.deleted).count()
    }
    pub fn is_overdue(&self, now_ms: u64) -> bool {
        self.status.is_active() && self.due_at_ms.is_some_and(|d| now_ms > d)
    }
    pub fn reply_depth(&self, parent_id: &str) -> SpecResult<usize> {
        let mut depth = 1usize;
        let mut cur = Some(parent_id);
        let mut seen = BTreeSet::new();
        while let Some(cid) = cur {
            if !seen.insert(cid.to_string()) {
                return Err(SessionNoteError::CycleDetected(
                    parent_id.to_string(),
                    cid.to_string(),
                ));
            }
            let item = self
                .comments
                .iter()
                .find(|c| c.id == cid)
                .ok_or_else(|| SessionNoteError::InvalidReplyParent(cid.to_string()))?;
            match &item.parent_id {
                Some(p) => {
                    depth += 1;
                    cur = Some(p.as_str());
                }
                None => break,
            }
        }
        Ok(depth)
    }
    pub fn build_reply_tree(&self) -> Vec<ReplyNode> {
        fn build(items: &[CommentItem], parent: Option<&str>, depth: usize) -> Vec<ReplyNode> {
            items
                .iter()
                .filter(|c| c.parent_id.as_deref() == parent)
                .map(|c| ReplyNode {
                    comment_id: c.id.clone(),
                    depth,
                    children: build(items, Some(c.id.as_str()), depth + 1),
                })
                .collect()
        }
        build(&self.comments, None, 0)
    }
}

pub fn extract_mentions(body: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '@' && (i == 0 || !chars[i - 1].is_ascii_alphanumeric()) {
            let start = i + 1;
            let mut end = start;
            while end < chars.len()
                && (chars[end].is_ascii_alphanumeric() || matches!(chars[end], '_' | '-' | '.'))
            {
                end += 1;
            }
            if end > start {
                out.insert(chars[start..end].iter().collect());
            }
            i = end;
            continue;
        }
        i += 1;
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub actor_id: String,
    pub action: String,
    pub target_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadFilter {
    pub status_in: BTreeSet<ReviewStatus>,
    pub priority_min: Option<NotePriority>,
    pub assignee_id: Option<String>,
    pub keyword: Option<String>,
    pub include_archived: bool,
    pub overdue_at_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    TimestampAsc,
    PriorityDesc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgressReport {
    pub total_markers: usize,
    pub total_threads: usize,
    pub total_comments: usize,
    pub active_threads: usize,
    pub overdue_threads: usize,
    pub completion_ratio_bps: u32,
    pub status_counts: BTreeMap<ReviewStatus, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreSnapshot {
    pub session_id: String,
    pub marker_hashes: BTreeMap<String, u64>,
    pub thread_hashes: BTreeMap<String, u64>,
    pub checksum: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_markers: Vec<String>,
    pub modified_markers: Vec<String>,
    pub added_threads: Vec<String>,
    pub modified_threads: Vec<String>,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.added_markers.is_empty()
            && self.modified_markers.is_empty()
            && self.added_threads.is_empty()
            && self.modified_threads.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionNoteStore {
    pub session_id: String,
    pub session_title: String,
    pub frame_rate: FrameRate,
    pub sample_rate_hz: u32,
    pub duration_ms: u64,
    collaborators: BTreeMap<String, Collaborator>,
    markers: BTreeMap<String, TimestampMarker>,
    threads: BTreeMap<String, CommentThread>,
    audit_log: Vec<AuditEntry>,
    next_seq: u64,
}

impl SessionNoteStore {
    pub fn new(
        session_id: &str,
        title: &str,
        frame_rate: FrameRate,
        sample_rate_hz: u32,
        duration_ms: u64,
    ) -> SpecResult<Self> {
        check_id("工程ID", session_id)?;
        check_text("工程标题", title, MAX_TITLE_CHARS)?;
        frame_rate.validate()?;
        if sample_rate_hz == 0 || duration_ms == 0 || duration_ms > MAX_DURATION_MS {
            return Err(SessionNoteError::InvalidTimestamp(
                "工程参数无效".to_string(),
            ));
        }
        Ok(Self {
            session_id: session_id.to_string(),
            session_title: title.to_string(),
            frame_rate,
            sample_rate_hz,
            duration_ms,
            collaborators: BTreeMap::new(),
            markers: BTreeMap::new(),
            threads: BTreeMap::new(),
            audit_log: Vec::new(),
            next_seq: 1,
        })
    }

    pub fn with_defaults(id: &str, title: &str, duration_ms: u64) -> SpecResult<Self> {
        Self::new(
            id,
            title,
            FrameRate::fps_24(),
            DEFAULT_SAMPLE_RATE_HZ,
            duration_ms,
        )
    }

    pub fn markers(&self) -> &BTreeMap<String, TimestampMarker> {
        &self.markers
    }
    pub fn threads(&self) -> &BTreeMap<String, CommentThread> {
        &self.threads
    }
    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    fn require_active(&self, id: &str) -> SpecResult<&Collaborator> {
        let m = self
            .collaborators
            .get(id)
            .ok_or_else(|| SessionNoteError::CollaboratorNotFound(id.to_string()))?;
        if !m.active {
            return Err(SessionNoteError::CollaboratorInactive(id.to_string()));
        }
        Ok(m)
    }

    fn log(&mut self, ts: u64, actor: &str, action: &str, target: &str) {
        self.audit_log.push(AuditEntry {
            seq: self.next_seq,
            timestamp_ms: ts,
            actor_id: actor.to_string(),
            action: action.to_string(),
            target_id: target.to_string(),
        });
        self.next_seq = self.next_seq.saturating_add(1);
    }

    pub fn add_collaborator(&mut self, member: Collaborator, ts: u64) -> SpecResult<()> {
        if self.collaborators.len() >= MAX_COLLABORATORS {
            return Err(SessionNoteError::LimitExceeded(
                "协作成员",
                MAX_COLLABORATORS,
            ));
        }
        if self.collaborators.contains_key(&member.id) {
            return Err(SessionNoteError::CollaboratorDuplicate(member.id));
        }
        let id = member.id.clone();
        self.collaborators.insert(id.clone(), member);
        self.log(ts, &id, "加入协作", &id);
        Ok(())
    }

    pub fn set_collaborator_active(
        &mut self,
        actor: &str,
        target: &str,
        active: bool,
        ts: u64,
    ) -> SpecResult<()> {
        if !self.require_active(actor)?.role.can_manage() {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "成员管理".to_string(),
            ));
        }
        let m = self
            .collaborators
            .get_mut(target)
            .ok_or_else(|| SessionNoteError::CollaboratorNotFound(target.to_string()))?;
        m.active = active;
        self.log(
            ts,
            actor,
            if active {
                "启用成员"
            } else {
                "停用成员"
            },
            target,
        );
        Ok(())
    }

    pub fn create_marker(
        &mut self,
        id: &str,
        title: &str,
        kind: MarkerKind,
        priority: NotePriority,
        anchor: TimestampAnchor,
        tags: &[String],
        author: &str,
        ts: u64,
    ) -> SpecResult<()> {
        if self.markers.len() >= MAX_MARKERS {
            return Err(SessionNoteError::LimitExceeded("时间码标记", MAX_MARKERS));
        }
        check_id("标记ID", id)?;
        check_text("标记标题", title, MAX_TITLE_CHARS)?;
        if self.markers.contains_key(id) {
            return Err(SessionNoteError::MarkerDuplicate(id.to_string()));
        }
        if !self.require_active(author)?.role.can_write() {
            return Err(SessionNoteError::InsufficientPermission(
                author.to_string(),
                "创建标记".to_string(),
            ));
        }
        anchor.validate()?;
        if anchor.end_ms > self.duration_ms {
            return Err(SessionNoteError::InvalidTimestamp(
                "标记超出工程时长".to_string(),
            ));
        }
        let norm_tags = check_tags(tags)?;
        self.markers.insert(
            id.to_string(),
            TimestampMarker {
                id: id.to_string(),
                title: title.to_string(),
                kind,
                priority,
                state: MarkerState::Active,
                anchor,
                tags: norm_tags,
                author_id: author.to_string(),
                revision: 1,
                linked_ids: BTreeSet::new(),
            },
        );
        self.log(ts, author, "新建标记", id);
        Ok(())
    }

    pub fn set_marker_locked(
        &mut self,
        marker_id: &str,
        actor: &str,
        locked: bool,
        ts: u64,
    ) -> SpecResult<()> {
        if !self.require_active(actor)?.role.can_lock() {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "锁定标记".to_string(),
            ));
        }
        let m = self
            .markers
            .get_mut(marker_id)
            .ok_or_else(|| SessionNoteError::MarkerNotFound(marker_id.to_string()))?;
        m.state = if locked {
            MarkerState::Locked
        } else {
            MarkerState::Active
        };
        m.revision = m.revision.saturating_add(1);
        self.log(
            ts,
            actor,
            if locked {
                "锁定标记"
            } else {
                "解锁标记"
            },
            marker_id,
        );
        Ok(())
    }

    pub fn link_markers(
        &mut self,
        from_id: &str,
        to_id: &str,
        actor: &str,
        ts: u64,
    ) -> SpecResult<()> {
        if !self.require_active(actor)?.role.can_write() {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "关联标记".to_string(),
            ));
        }
        if from_id == to_id || self.reaches(to_id, from_id) {
            return Err(SessionNoteError::CycleDetected(
                from_id.to_string(),
                to_id.to_string(),
            ));
        }
        if !self.markers.contains_key(from_id) {
            return Err(SessionNoteError::MarkerNotFound(from_id.to_string()));
        }
        if !self.markers.contains_key(to_id) {
            return Err(SessionNoteError::MarkerNotFound(to_id.to_string()));
        }
        if let Some(m) = self.markers.get_mut(from_id) {
            m.linked_ids.insert(to_id.to_string());
            m.revision = m.revision.saturating_add(1);
        }
        self.log(ts, actor, "关联标记", from_id);
        Ok(())
    }

    fn reaches(&self, start: &str, goal: &str) -> bool {
        let mut stack = vec![start];
        let mut seen = BTreeSet::new();
        while let Some(cur) = stack.pop() {
            if cur == goal {
                return true;
            }
            if seen.insert(cur) {
                if let Some(m) = self.markers.get(cur) {
                    for next in &m.linked_ids {
                        stack.push(next.as_str());
                    }
                }
            }
        }
        false
    }

    pub fn ripple_shift_after(
        &mut self,
        actor: &str,
        pivot_ms: u64,
        delta_ms: i64,
        ts: u64,
    ) -> SpecResult<usize> {
        if !self.require_active(actor)?.role.can_lock() {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "批量平移".to_string(),
            ));
        }
        let ids: Vec<String> = self
            .markers
            .values()
            .filter(|m| m.state == MarkerState::Active && m.anchor.start_ms >= pivot_ms)
            .map(|m| m.id.clone())
            .collect();
        let mut next = Vec::with_capacity(ids.len());
        for id in &ids {
            if let Some(m) = self.markers.get(id) {
                let shifted = m.anchor.shift_by_ms(delta_ms, self.sample_rate_hz)?;
                if shifted.end_ms > self.duration_ms {
                    return Err(SessionNoteError::InvalidTimestamp(
                        "平移后超出工程时长".to_string(),
                    ));
                }
                next.push((id.clone(), shifted));
            }
        }
        let count = next.len();
        for (id, anchor) in next {
            if let Some(m) = self.markers.get_mut(&id) {
                m.anchor = anchor;
                m.revision = m.revision.saturating_add(1);
            }
        }
        self.log(ts, actor, "波纹平移", &count.to_string());
        Ok(count)
    }

    pub fn create_thread(
        &mut self,
        id: &str,
        marker_id: &str,
        title: &str,
        priority: NotePriority,
        assignee: Option<&str>,
        due_at_ms: Option<u64>,
        actor: &str,
        ts: u64,
    ) -> SpecResult<()> {
        if self.threads.len() >= MAX_THREADS {
            return Err(SessionNoteError::LimitExceeded("评论线程", MAX_THREADS));
        }
        check_id("线程ID", id)?;
        check_text("线程标题", title, MAX_TITLE_CHARS)?;
        if self.threads.contains_key(id) {
            return Err(SessionNoteError::ThreadDuplicate(id.to_string()));
        }
        if !self.markers.contains_key(marker_id) {
            return Err(SessionNoteError::MarkerNotFound(marker_id.to_string()));
        }
        if !self.require_active(actor)?.role.can_write() {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "创建线程".to_string(),
            ));
        }
        if let Some(a) = assignee {
            let _ = self.require_active(a)?;
        }
        self.threads.insert(
            id.to_string(),
            CommentThread {
                id: id.to_string(),
                marker_id: marker_id.to_string(),
                title: title.to_string(),
                status: ReviewStatus::Open,
                priority,
                assignee_id: assignee.map(str::to_string),
                comments: Vec::new(),
                history: Vec::new(),
                due_at_ms,
                created_at_ms: ts,
                updated_at_ms: ts,
                revision: 1,
            },
        );
        self.log(ts, actor, "新建线程", id);
        Ok(())
    }

    pub fn add_comment(
        &mut self,
        thread_id: &str,
        comment_id: &str,
        parent_id: Option<&str>,
        author: &str,
        body: &str,
        ts: u64,
    ) -> SpecResult<()> {
        check_id("评论ID", comment_id)?;
        check_text("评论正文", body, MAX_BODY_CHARS)?;
        if !self.require_active(author)?.role.can_write() {
            return Err(SessionNoteError::InsufficientPermission(
                author.to_string(),
                "发表评论".to_string(),
            ));
        }
        let mentions = extract_mentions(body);
        if mentions.len() > MAX_MENTIONS {
            return Err(SessionNoteError::LimitExceeded("提及人数", MAX_MENTIONS));
        }
        let unknown: Vec<String> = mentions
            .iter()
            .filter(|m| !self.collaborators.contains_key(*m))
            .cloned()
            .collect();
        if !unknown.is_empty() {
            return Err(SessionNoteError::UnresolvedMentions(unknown));
        }
        let t = self
            .threads
            .get_mut(thread_id)
            .ok_or_else(|| SessionNoteError::ThreadNotFound(thread_id.to_string()))?;
        if t.status == ReviewStatus::Archived {
            return Err(SessionNoteError::ThreadArchived(thread_id.to_string()));
        }
        if t.comments.len() >= MAX_COMMENTS_PER_THREAD {
            return Err(SessionNoteError::LimitExceeded(
                "线程评论",
                MAX_COMMENTS_PER_THREAD,
            ));
        }
        if t.comments.iter().any(|c| c.id == comment_id) {
            return Err(SessionNoteError::CommentDuplicate(comment_id.to_string()));
        }
        if let Some(pid) = parent_id {
            let depth = t.reply_depth(pid)?;
            if depth > MAX_REPLY_DEPTH {
                return Err(SessionNoteError::ReplyDepthExceeded(depth, MAX_REPLY_DEPTH));
            }
        }
        t.comments.push(CommentItem {
            id: comment_id.to_string(),
            parent_id: parent_id.map(str::to_string),
            author_id: author.to_string(),
            body: body.to_string(),
            mentions,
            reactions: BTreeMap::new(),
            deleted: false,
            created_at_ms: ts,
            edit_history: Vec::new(),
        });
        t.updated_at_ms = ts;
        t.revision = t.revision.saturating_add(1);
        self.log(ts, author, "发表评论", comment_id);
        Ok(())
    }

    fn comment_mut(
        &mut self,
        thread_id: &str,
        comment_id: &str,
        ts: u64,
    ) -> SpecResult<&mut CommentItem> {
        let t = self
            .threads
            .get_mut(thread_id)
            .ok_or_else(|| SessionNoteError::ThreadNotFound(thread_id.to_string()))?;
        t.updated_at_ms = ts;
        t.revision = t.revision.saturating_add(1);
        let c = t
            .comments
            .iter_mut()
            .find(|x| x.id == comment_id)
            .ok_or_else(|| SessionNoteError::CommentNotFound(comment_id.to_string()))?;
        if c.deleted {
            return Err(SessionNoteError::CommentDeleted(comment_id.to_string()));
        }
        Ok(c)
    }

    pub fn edit_comment(
        &mut self,
        tid: &str,
        cid: &str,
        actor: &str,
        body: &str,
        ts: u64,
    ) -> SpecResult<()> {
        check_text("评论正文", body, MAX_BODY_CHARS)?;
        let can_manage = self.require_active(actor)?.role.can_manage();
        let c = self.comment_mut(tid, cid, ts)?;
        if c.author_id != actor && !can_manage {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "编辑他人评论".to_string(),
            ));
        }
        let prev = std::mem::replace(&mut c.body, body.to_string());
        c.edit_history.push(prev);
        c.mentions = extract_mentions(body);
        self.log(ts, actor, "编辑评论", cid);
        Ok(())
    }

    pub fn delete_comment(&mut self, tid: &str, cid: &str, actor: &str, ts: u64) -> SpecResult<()> {
        let can_manage = self.require_active(actor)?.role.can_manage();
        let c = self.comment_mut(tid, cid, ts)?;
        if c.author_id != actor && !can_manage {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "删除他人评论".to_string(),
            ));
        }
        c.deleted = true;
        c.body.clear();
        self.log(ts, actor, "删除评论", cid);
        Ok(())
    }

    pub fn add_reaction(
        &mut self,
        tid: &str,
        cid: &str,
        actor: &str,
        key: &str,
        ts: u64,
    ) -> SpecResult<()> {
        check_text("表态标识", key, 16)?;
        if !self.require_active(actor)?.role.can_write() {
            return Err(SessionNoteError::InsufficientPermission(
                actor.to_string(),
                "添加表态".to_string(),
            ));
        }
        let c = self.comment_mut(tid, cid, ts)?;
        if !c
            .reactions
            .entry(key.to_string())
            .or_default()
            .insert(actor.to_string())
        {
            return Err(SessionNoteError::DuplicateReaction(
                cid.to_string(),
                key.to_string(),
            ));
        }
        self.log(ts, actor, "表态", cid);
        Ok(())
    }

    pub fn transition_status(
        &mut self,
        thread_id: &str,
        target: ReviewStatus,
        actor: &str,
        reason: &str,
        expected_rev: Option<u64>,
        ts: u64,
    ) -> SpecResult<()> {
        let role = self.require_active(actor)?.role;
        let t = self
            .threads
            .get_mut(thread_id)
            .ok_or_else(|| SessionNoteError::ThreadNotFound(thread_id.to_string()))?;
        if let Some(exp) = expected_rev {
            if exp != t.revision {
                return Err(SessionNoteError::RevisionConflict(exp, t.revision));
            }
        }
        let from = t.status;
        from.check_transition(target, role, reason)?;
        t.status = target;
        t.updated_at_ms = ts;
        t.revision = t.revision.saturating_add(1);
        t.history.push(TransitionRecord {
            from,
            to: target,
            actor_id: actor.to_string(),
            reason: reason.to_string(),
            timestamp_ms: ts,
        });
        self.log(ts, actor, "状态流转", thread_id);
        Ok(())
    }

    pub fn query_threads(&self, filter: &ThreadFilter, sort: SortOrder) -> Vec<&CommentThread> {
        let kw = filter.keyword.as_ref().map(|s| s.to_lowercase());
        let mut out: Vec<&CommentThread> = self
            .threads
            .values()
            .filter(|t| {
                if !filter.include_archived && t.status == ReviewStatus::Archived {
                    return false;
                }
                if !filter.status_in.is_empty() && !filter.status_in.contains(&t.status) {
                    return false;
                }
                if let Some(p) = filter.priority_min {
                    if t.priority.weight() < p.weight() {
                        return false;
                    }
                }
                if let Some(a) = &filter.assignee_id {
                    if t.assignee_id.as_deref() != Some(a.as_str()) {
                        return false;
                    }
                }
                if let Some(now) = filter.overdue_at_ms {
                    if !t.is_overdue(now) {
                        return false;
                    }
                }
                if let Some(k) = &kw {
                    let hit = t.title.to_lowercase().contains(k)
                        || t.comments
                            .iter()
                            .any(|c| !c.deleted && c.body.to_lowercase().contains(k));
                    if !hit {
                        return false;
                    }
                }
                true
            })
            .collect();
        out.sort_by(|a, b| match sort {
            SortOrder::TimestampAsc => self
                .markers
                .get(&a.marker_id)
                .map_or(0, |m| m.anchor.start_ms)
                .cmp(
                    &self
                        .markers
                        .get(&b.marker_id)
                        .map_or(0, |m| m.anchor.start_ms),
                ),
            SortOrder::PriorityDesc => b
                .priority
                .weight()
                .cmp(&a.priority.weight())
                .then_with(|| b.updated_at_ms.cmp(&a.updated_at_ms)),
        });
        out
    }

    pub fn build_progress_report(&self, now_ms: u64) -> ProgressReport {
        let mut status_counts = BTreeMap::new();
        let (mut total_comments, mut active_threads, mut overdue_threads, mut done) = (0, 0, 0, 0);
        for t in self.threads.values() {
            *status_counts.entry(t.status).or_insert(0) += 1;
            total_comments += t.active_comment_count();
            if t.status.is_active() {
                active_threads += 1;
            }
            if t.status.is_done() {
                done += 1;
            }
            if t.is_overdue(now_ms) {
                overdue_threads += 1;
            }
        }
        let bps = if self.threads.is_empty() {
            10_000
        } else {
            (done * 10_000 / self.threads.len()) as u32
        };
        ProgressReport {
            total_markers: self.markers.len(),
            total_threads: self.threads.len(),
            total_comments,
            active_threads,
            overdue_threads,
            completion_ratio_bps: bps,
            status_counts,
        }
    }

    pub fn take_snapshot(&self) -> StoreSnapshot {
        let base = 14_695_981_039_346_656_037u64;
        let marker_hashes: BTreeMap<String, u64> = self
            .markers
            .iter()
            .map(|(k, m)| {
                (
                    k.clone(),
                    fnv1a(fnv1a(base, m.title.as_bytes()), &m.revision.to_le_bytes()),
                )
            })
            .collect();
        let thread_hashes: BTreeMap<String, u64> = self
            .threads
            .iter()
            .map(|(k, t)| {
                (
                    k.clone(),
                    fnv1a(
                        fnv1a(base, t.status.label_zh().as_bytes()),
                        &t.revision.to_le_bytes(),
                    ),
                )
            })
            .collect();
        let mut checksum = fnv1a(base, self.session_id.as_bytes());
        for (k, v) in &marker_hashes {
            checksum = fnv1a(fnv1a(checksum, k.as_bytes()), &v.to_le_bytes());
        }
        for (k, v) in &thread_hashes {
            checksum = fnv1a(fnv1a(checksum, k.as_bytes()), &v.to_le_bytes());
        }
        StoreSnapshot {
            session_id: self.session_id.clone(),
            marker_hashes,
            thread_hashes,
            checksum,
        }
    }

    pub fn diff_snapshots(
        before: &StoreSnapshot,
        after: &StoreSnapshot,
    ) -> SpecResult<SnapshotDiff> {
        if before.session_id != after.session_id {
            return Err(SessionNoteError::SnapshotMismatch(format!(
                "{} != {}",
                before.session_id, after.session_id
            )));
        }
        let scan = |old: &BTreeMap<String, u64>, new: &BTreeMap<String, u64>| {
            let (mut added, mut modified) = (Vec::new(), Vec::new());
            for (id, h) in new {
                match old.get(id) {
                    None => added.push(id.clone()),
                    Some(p) if p != h => modified.push(id.clone()),
                    _ => {}
                }
            }
            (added, modified)
        };
        let (added_markers, modified_markers) = scan(&before.marker_hashes, &after.marker_hashes);
        let (added_threads, modified_threads) = scan(&before.thread_hashes, &after.thread_hashes);
        Ok(SnapshotDiff {
            added_markers,
            modified_markers,
            added_threads,
            modified_threads,
        })
    }

    pub fn export_markdown(&self, now_ms: u64) -> SpecResult<String> {
        let r = self.build_progress_report(now_ms);
        let mut out = format!(
            "# {}\n\n标记：{} | 线程：{} | 评论：{} | 完成率：{:.2}%\n\n",
            self.session_title,
            r.total_markers,
            r.total_threads,
            r.total_comments,
            (r.completion_ratio_bps as f64) / 100.0
        );
        for m in self.markers.values() {
            out.push_str(&format!(
                "- [{}] {}（{}）\n",
                m.anchor.to_timecode_span()?,
                m.title,
                m.kind.label_zh()
            ));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
