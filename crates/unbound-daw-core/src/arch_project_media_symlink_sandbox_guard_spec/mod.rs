use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_SYMLINK_HOPS: usize = 8;
const DEFAULT_MAX_PATH_BYTES: usize = 1024;
const DEFAULT_MAX_PATH_COMPONENTS: usize = 64;
const MAX_ALLOWED_SYMLINK_HOPS: usize = 64;
const MIN_PATH_BYTES: usize = 16;
const MAX_ALLOWED_PATH_BYTES: usize = 4096;
const MIN_PATH_COMPONENTS: usize = 2;
const MAX_ALLOWED_PATH_COMPONENTS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccessMode {
    ReadOnly,
    ReadWrite,
}

impl AccessMode {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::ReadOnly => "只读",
            Self::ReadWrite => "读写",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SandboxEntryKind {
    RegularFile,
    Directory,
    Symlink,
}

impl SandboxEntryKind {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::RegularFile => "普通文件",
            Self::Directory => "目录",
            Self::Symlink => "符号链接",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxNode {
    pub kind: SandboxEntryKind,
    pub symlink_target: Option<String>,
    pub size_bytes: u64,
    pub canonical_inode: Option<u64>,
}

impl SandboxNode {
    pub fn regular_file(size_bytes: u64) -> Self {
        Self {
            kind: SandboxEntryKind::RegularFile,
            symlink_target: None,
            size_bytes,
            canonical_inode: None,
        }
    }

    pub fn regular_file_with_inode(size_bytes: u64, inode: u64) -> Self {
        Self {
            kind: SandboxEntryKind::RegularFile,
            symlink_target: None,
            size_bytes,
            canonical_inode: Some(inode),
        }
    }

    pub fn directory() -> Self {
        Self {
            kind: SandboxEntryKind::Directory,
            symlink_target: None,
            size_bytes: 0,
            canonical_inode: None,
        }
    }

    pub fn directory_with_inode(inode: u64) -> Self {
        Self {
            kind: SandboxEntryKind::Directory,
            symlink_target: None,
            size_bytes: 0,
            canonical_inode: Some(inode),
        }
    }

    pub fn symlink(target: impl Into<String>) -> Self {
        Self {
            kind: SandboxEntryKind::Symlink,
            symlink_target: Some(target.into()),
            size_bytes: 0,
            canonical_inode: None,
        }
    }

    pub fn symlink_with_inode(target: impl Into<String>, inode: u64) -> Self {
        Self {
            kind: SandboxEntryKind::Symlink,
            symlink_target: Some(target.into()),
            size_bytes: 0,
            canonical_inode: Some(inode),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VirtualMediaFs {
    entries: BTreeMap<String, SandboxNode>,
}

impl VirtualMediaFs {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, path: &str, node: SandboxNode) -> Result<(), GuardError> {
        let normalized = normalize_absolute_path(path)?;
        self.entries.insert(normalized, node);
        Ok(())
    }

    pub fn get(&self, path: &str) -> Option<&SandboxNode> {
        let normalized = normalize_absolute_path(path).ok()?;
        self.entries.get(&normalized)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn keys(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOnlyMount {
    pub mount_id: String,
    pub virtual_prefix: String,
    pub host_root: String,
    pub allowed_extensions: BTreeSet<String>,
    pub allow_nested_symlinks: bool,
    pub max_mount_depth: usize,
    pub enabled: bool,
}

impl ReadOnlyMount {
    pub fn new(
        mount_id: impl Into<String>,
        virtual_prefix: impl Into<String>,
        host_root: impl Into<String>,
    ) -> Self {
        Self {
            mount_id: mount_id.into(),
            virtual_prefix: virtual_prefix.into(),
            host_root: host_root.into(),
            allowed_extensions: BTreeSet::new(),
            allow_nested_symlinks: false,
            max_mount_depth: 2,
            enabled: true,
        }
    }

    pub fn with_allowed_extensions(mut self, exts: impl IntoIterator<Item = String>) -> Self {
        self.allowed_extensions = exts
            .into_iter()
            .map(|item| normalize_extension(&item))
            .filter(|item| !item.is_empty())
            .collect();
        self
    }

    pub fn with_nested_symlinks(mut self, allow: bool, max_depth: usize) -> Self {
        self.allow_nested_symlinks = allow;
        self.max_mount_depth = max_depth;
        self
    }

    pub fn matches_extension(&self, path: &str) -> bool {
        if self.allowed_extensions.is_empty() {
            return true;
        }
        match extract_extension(path) {
            Some(ext) => self.allowed_extensions.contains(&ext),
            None => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPolicy {
    pub sandbox_root: String,
    pub max_symlink_hops: usize,
    pub max_path_bytes: usize,
    pub max_path_components: usize,
    pub allow_absolute_symlinks_inside_root: bool,
    pub allow_dangling_symlinks_on_write: bool,
    pub enforce_extension_policy: bool,
    pub denied_extensions: BTreeSet<String>,
    pub read_only_mounts: BTreeMap<String, ReadOnlyMount>,
}

impl SandboxPolicy {
    pub fn new(sandbox_root: impl Into<String>) -> Self {
        Self {
            sandbox_root: sandbox_root.into(),
            max_symlink_hops: DEFAULT_MAX_SYMLINK_HOPS,
            max_path_bytes: DEFAULT_MAX_PATH_BYTES,
            max_path_components: DEFAULT_MAX_PATH_COMPONENTS,
            allow_absolute_symlinks_inside_root: true,
            allow_dangling_symlinks_on_write: false,
            enforce_extension_policy: true,
            denied_extensions: default_denied_extensions(),
            read_only_mounts: BTreeMap::new(),
        }
    }

    pub fn register_mount(&mut self, mount: ReadOnlyMount) -> Result<(), GuardError> {
        let mount_id = mount.mount_id.trim().to_string();
        if mount_id.is_empty() {
            return Err(GuardError::MountConflict {
                mount_id: String::new(),
                reason: "挂载标识不能为空".to_string(),
            });
        }
        if self.read_only_mounts.contains_key(&mount_id) {
            return Err(GuardError::MountConflict {
                mount_id,
                reason: "挂载标识已存在".to_string(),
            });
        }
        let norm_root = normalize_absolute_path(&self.sandbox_root)?;
        let norm_prefix = normalize_absolute_path(&mount.virtual_prefix)?;
        let norm_host = normalize_absolute_path(&mount.host_root)?;
        if !is_within_root(&norm_prefix, &norm_root) || norm_prefix == norm_root {
            return Err(GuardError::MountConflict {
                mount_id,
                reason: "虚拟挂载前缀必须位于沙箱根目录之下且不能等于根目录".to_string(),
            });
        }
        if is_within_root(&norm_root, &norm_host) {
            return Err(GuardError::MountConflict {
                mount_id,
                reason: "只读挂载宿主机根目录不能包含沙箱根目录".to_string(),
            });
        }
        for existing in self.read_only_mounts.values() {
            if !existing.enabled {
                continue;
            }
            let existing_prefix = normalize_absolute_path(&existing.virtual_prefix)?;
            if is_within_root(&norm_prefix, &existing_prefix)
                || is_within_root(&existing_prefix, &norm_prefix)
            {
                return Err(GuardError::MountConflict {
                    mount_id,
                    reason: format!("虚拟挂载前缀与现有挂载 {} 存在重叠", existing.mount_id),
                });
            }
        }
        let mut normalized_mount = mount;
        normalized_mount.mount_id = mount_id.clone();
        normalized_mount.virtual_prefix = norm_prefix;
        normalized_mount.host_root = norm_host;
        self.read_only_mounts.insert(mount_id, normalized_mount);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), GuardError> {
        let norm_root = normalize_absolute_path(&self.sandbox_root)?;
        if norm_root == "/" {
            return Err(GuardError::InvalidPolicy {
                reason: "沙箱根目录不能设为系统根目录".to_string(),
            });
        }
        if self.max_symlink_hops == 0 || self.max_symlink_hops > MAX_ALLOWED_SYMLINK_HOPS {
            return Err(GuardError::InvalidPolicy {
                reason: format!(
                    "符号链接跳转深度上限必须在 1 到 {} 之间，当前为 {}",
                    MAX_ALLOWED_SYMLINK_HOPS, self.max_symlink_hops
                ),
            });
        }
        if self.max_path_bytes < MIN_PATH_BYTES || self.max_path_bytes > MAX_ALLOWED_PATH_BYTES {
            return Err(GuardError::InvalidPolicy {
                reason: format!(
                    "路径字节上限必须在 {} 到 {} 之间，当前为 {}",
                    MIN_PATH_BYTES, MAX_ALLOWED_PATH_BYTES, self.max_path_bytes
                ),
            });
        }
        if self.max_path_components < MIN_PATH_COMPONENTS
            || self.max_path_components > MAX_ALLOWED_PATH_COMPONENTS
        {
            return Err(GuardError::InvalidPolicy {
                reason: format!(
                    "路径段数上限必须在 {} 到 {} 之间，当前为 {}",
                    MIN_PATH_COMPONENTS, MAX_ALLOWED_PATH_COMPONENTS, self.max_path_components
                ),
            });
        }
        let mut seen_prefixes: Vec<(String, String)> = Vec::new();
        for (key, mount) in &self.read_only_mounts {
            if key.trim().is_empty() || mount.mount_id.trim().is_empty() {
                return Err(GuardError::InvalidPolicy {
                    reason: "只读挂载标识不能为空".to_string(),
                });
            }
            if key != &mount.mount_id {
                return Err(GuardError::InvalidPolicy {
                    reason: format!("只读挂载键 {} 与挂载标识 {} 不一致", key, mount.mount_id),
                });
            }
            let norm_prefix = normalize_absolute_path(&mount.virtual_prefix)?;
            let norm_host = normalize_absolute_path(&mount.host_root)?;
            if !is_within_root(&norm_prefix, &norm_root) || norm_prefix == norm_root {
                return Err(GuardError::InvalidPolicy {
                    reason: format!(
                        "只读挂载 {} 的虚拟前缀必须严格位于沙箱根目录之内",
                        mount.mount_id
                    ),
                });
            }
            if is_within_root(&norm_root, &norm_host) {
                return Err(GuardError::InvalidPolicy {
                    reason: format!(
                        "只读挂载 {} 的宿主机根目录不能包覆沙箱根目录",
                        mount.mount_id
                    ),
                });
            }
            if mount.allow_nested_symlinks && mount.max_mount_depth == 0 {
                return Err(GuardError::InvalidPolicy {
                    reason: format!(
                        "只读挂载 {} 允许嵌套符号链接时最大深度不能为 0",
                        mount.mount_id
                    ),
                });
            }
            if mount.enabled {
                for (prev_id, prev_prefix) in &seen_prefixes {
                    if is_within_root(&norm_prefix, prev_prefix)
                        || is_within_root(prev_prefix, &norm_prefix)
                    {
                        return Err(GuardError::MountConflict {
                            mount_id: mount.mount_id.clone(),
                            reason: format!("虚拟挂载前缀与挂载 {} 重叠", prev_id),
                        });
                    }
                }
                seen_prefixes.push((mount.mount_id.clone(), norm_prefix));
            }
        }
        Ok(())
    }
}

pub fn default_denied_extensions() -> BTreeSet<String> {
    let items = ["exe", "dll", "so", "dylib", "sh", "bat", "cmd", "ps1", "js"];
    items.iter().map(|s| (*s).to_string()).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardError {
    InvalidPath {
        path: String,
        reason: String,
    },
    InvalidPolicy {
        reason: String,
    },
    PathTooLong {
        path: String,
        actual: usize,
        limit: usize,
    },
    TooManyComponents {
        path: String,
        actual: usize,
        limit: usize,
    },
    SymlinkDepthExceeded {
        path: String,
        hops: usize,
        limit: usize,
    },
    SymlinkLoopDetected {
        path: String,
        cycle_path: String,
        chain: Vec<String>,
    },
    SandboxEscape {
        path: String,
        target: String,
        sandbox_root: String,
    },
    AbsoluteSymlinkDenied {
        path: String,
        target: String,
    },
    WriteToReadOnlyMount {
        path: String,
        mount_id: String,
    },
    SymlinkDisabledInMount {
        path: String,
        mount_id: String,
    },
    ExtensionNotAllowed {
        path: String,
        extension: String,
        reason: String,
    },
    EntryNotFound {
        path: String,
    },
    MountConflict {
        mount_id: String,
        reason: String,
    },
}

impl fmt::Display for GuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath { path, reason } => {
                write!(f, "非法路径 [{}]：{}", path, reason)
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "非法沙箱策略：{}", reason)
            }
            Self::PathTooLong {
                path,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "路径长度超出上限 [{}]：实际 {} 字节，上限 {} 字节",
                    path, actual, limit
                )
            }
            Self::TooManyComponents {
                path,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "路径层级超出上限 [{}]：实际 {} 层，上限 {} 层",
                    path, actual, limit
                )
            }
            Self::SymlinkDepthExceeded { path, hops, limit } => {
                write!(
                    f,
                    "符号链接跳转深度超出上限 [{}]：已跳转 {} 次，上限 {} 次",
                    path, hops, limit
                )
            }
            Self::SymlinkLoopDetected {
                path,
                cycle_path,
                chain,
            } => {
                write!(
                    f,
                    "检测到符号链接循环引用 [{}]：回环节点 {}，链路 {}",
                    path,
                    cycle_path,
                    chain.join(" -> ")
                )
            }
            Self::SandboxEscape {
                path,
                target,
                sandbox_root,
            } => {
                write!(
                    f,
                    "拦截沙箱越界逃逸 [{}]：目标 {} 脱离沙箱根目录 {}",
                    path, target, sandbox_root
                )
            }
            Self::AbsoluteSymlinkDenied { path, target } => {
                write!(f, "禁止使用绝对符号链接 [{}]：目标 {}", path, target)
            }
            Self::WriteToReadOnlyMount { path, mount_id } => {
                write!(
                    f,
                    "禁止写入只读白名单挂载 [{}]：所属挂载 {}",
                    path, mount_id
                )
            }
            Self::SymlinkDisabledInMount { path, mount_id } => {
                write!(
                    f,
                    "只读挂载禁止嵌套符号链接 [{}]：所属挂载 {}",
                    path, mount_id
                )
            }
            Self::ExtensionNotAllowed {
                path,
                extension,
                reason,
            } => {
                write!(
                    f,
                    "文件扩展名不符合策略 [{}]：扩展名 .{}，原因：{}",
                    path, extension, reason
                )
            }
            Self::EntryNotFound { path } => {
                write!(f, "目标媒体条目不存在：{}", path)
            }
            Self::MountConflict { mount_id, reason } => {
                write!(f, "只读挂载配置冲突 [{}]：{}", mount_id, reason)
            }
        }
    }
}

impl Error for GuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    Allowed,
    BlockedDepthLimit,
    BlockedLoop,
    BlockedEscape,
    BlockedAbsoluteSymlink,
    BlockedReadOnlyWrite,
    BlockedMountSymlink,
    BlockedExtension,
    BlockedInvalidPath,
    BlockedNotFound,
}

impl AuditEventKind {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Allowed => "放行",
            Self::BlockedDepthLimit => "拦截跳转超限",
            Self::BlockedLoop => "拦截循环引用",
            Self::BlockedEscape => "拦截沙箱逃逸",
            Self::BlockedAbsoluteSymlink => "拦截绝对链接",
            Self::BlockedReadOnlyWrite => "拦截只读写入",
            Self::BlockedMountSymlink => "拦截挂载内链接",
            Self::BlockedExtension => "拦截扩展名违规",
            Self::BlockedInvalidPath => "拦截非法路径",
            Self::BlockedNotFound => "拦截条目缺失",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub sequence: u64,
    pub requested_path: String,
    pub resolved_path: Option<String>,
    pub mode: AccessMode,
    pub kind: AuditEventKind,
    pub hops_used: usize,
    pub mount_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub total_checks: u64,
    pub allowed_count: u64,
    pub blocked_count: u64,
    pub max_hops_observed: usize,
    pub by_kind: BTreeMap<AuditEventKind, u64>,
    pub by_mount: BTreeMap<String, u64>,
    pub compliance_score_bps: u32,
    pub is_compliant: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionOutcome {
    pub requested_path: String,
    pub resolved_path: String,
    pub hops: Vec<String>,
    pub mount_id: Option<String>,
    pub read_only: bool,
    pub entry_kind: SandboxEntryKind,
}

#[derive(Debug, Clone)]
pub struct MediaSymlinkSandboxGuard {
    policy: SandboxPolicy,
    audit_log: Vec<AuditEvent>,
    next_sequence: u64,
}

impl MediaSymlinkSandboxGuard {
    pub fn new(mut policy: SandboxPolicy) -> Result<Self, GuardError> {
        policy.validate()?;
        policy.sandbox_root = normalize_absolute_path(&policy.sandbox_root)?;
        for mount in policy.read_only_mounts.values_mut() {
            mount.virtual_prefix = normalize_absolute_path(&mount.virtual_prefix)?;
            mount.host_root = normalize_absolute_path(&mount.host_root)?;
        }
        Ok(Self {
            policy,
            audit_log: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn policy(&self) -> &SandboxPolicy {
        &self.policy
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn clear_audit_log(&mut self) {
        self.audit_log.clear();
    }

    pub fn audit_events_by_kind(&self, kind: AuditEventKind) -> Vec<&AuditEvent> {
        self.audit_log
            .iter()
            .filter(|event| event.kind == kind)
            .collect()
    }

    pub fn audit_summary(&self) -> AuditSummary {
        let mut total_checks = 0u64;
        let mut allowed_count = 0u64;
        let mut blocked_count = 0u64;
        let mut max_hops_observed = 0usize;
        let mut by_kind: BTreeMap<AuditEventKind, u64> = BTreeMap::new();
        let mut by_mount: BTreeMap<String, u64> = BTreeMap::new();

        for event in &self.audit_log {
            total_checks = total_checks.saturating_add(1);
            if event.kind == AuditEventKind::Allowed {
                allowed_count = allowed_count.saturating_add(1);
            } else {
                blocked_count = blocked_count.saturating_add(1);
            }
            if event.hops_used > max_hops_observed {
                max_hops_observed = event.hops_used;
            }
            let kind_counter = by_kind.entry(event.kind).or_insert(0);
            *kind_counter = kind_counter.saturating_add(1);
            if let Some(mount_id) = &event.mount_id {
                let mount_counter = by_mount.entry(mount_id.clone()).or_insert(0);
                *mount_counter = mount_counter.saturating_add(1);
            }
        }

        let compliance_score_bps = if total_checks == 0 {
            10000
        } else {
            let scaled = allowed_count.saturating_mul(10000) / total_checks;
            scaled.min(10000) as u32
        };

        let is_compliant = blocked_count == 0;

        AuditSummary {
            total_checks,
            allowed_count,
            blocked_count,
            max_hops_observed,
            by_kind,
            by_mount,
            compliance_score_bps,
            is_compliant,
        }
    }

    pub fn export_audit_rows(&self) -> Vec<BTreeMap<String, String>> {
        self.audit_log
            .iter()
            .map(|event| {
                let mut row = BTreeMap::new();
                row.insert("序号".to_string(), event.sequence.to_string());
                row.insert("请求路径".to_string(), event.requested_path.clone());
                row.insert(
                    "解析路径".to_string(),
                    event
                        .resolved_path
                        .clone()
                        .unwrap_or_else(|| "无".to_string()),
                );
                row.insert("访问模式".to_string(), event.mode.as_zh().to_string());
                row.insert("审计结果".to_string(), event.kind.as_zh().to_string());
                row.insert("跳转次数".to_string(), event.hops_used.to_string());
                row.insert(
                    "挂载标识".to_string(),
                    event.mount_id.clone().unwrap_or_else(|| "沙箱".to_string()),
                );
                row.insert("详情".to_string(), event.message.clone());
                row
            })
            .collect()
    }

    pub fn resolve(
        &mut self,
        fs: &VirtualMediaFs,
        requested: &str,
        mode: AccessMode,
    ) -> Result<ResolutionOutcome, GuardError> {
        if let Err(err) = self.validate_raw_input(requested) {
            self.record_event(
                requested,
                None,
                mode,
                AuditEventKind::BlockedInvalidPath,
                0,
                None,
                err.to_string(),
            );
            return Err(err);
        }

        let candidate = match resolve_input_against_root(requested, &self.policy.sandbox_root) {
            Ok(path) => path,
            Err(err) => {
                self.record_event(
                    requested,
                    None,
                    mode,
                    AuditEventKind::BlockedInvalidPath,
                    0,
                    None,
                    err.to_string(),
                );
                return Err(err);
            }
        };

        if let Err(err) = self.validate_normalized_limits(&candidate) {
            self.record_event(
                requested,
                None,
                mode,
                AuditEventKind::BlockedInvalidPath,
                0,
                None,
                err.to_string(),
            );
            return Err(err);
        }

        let initial_mount = self.find_mount_by_virtual_prefix(&candidate).cloned();
        let initial_allowed =
            is_within_root(&candidate, &self.policy.sandbox_root) || initial_mount.is_some();
        if !initial_allowed {
            let err = GuardError::SandboxEscape {
                path: requested.to_string(),
                target: candidate,
                sandbox_root: self.policy.sandbox_root.clone(),
            };
            self.record_event(
                requested,
                None,
                mode,
                AuditEventKind::BlockedEscape,
                0,
                None,
                err.to_string(),
            );
            return Err(err);
        }

        let mut active_mount: Option<ReadOnlyMount> = initial_mount;
        let mut current = if let Some(ref mount) = active_mount {
            map_virtual_to_host(&candidate, mount)
        } else {
            candidate
        };

        if let Some(ref mount) = active_mount
            && mode == AccessMode::ReadWrite
        {
            let err = GuardError::WriteToReadOnlyMount {
                path: requested.to_string(),
                mount_id: mount.mount_id.clone(),
            };
            self.record_event(
                requested,
                Some(current),
                mode,
                AuditEventKind::BlockedReadOnlyWrite,
                0,
                Some(mount.mount_id.clone()),
                err.to_string(),
            );
            return Err(err);
        }

        let mut visited_paths: BTreeSet<String> = BTreeSet::new();
        let mut visited_inodes: BTreeSet<u64> = BTreeSet::new();
        let mut hops: Vec<String> = Vec::new();
        let mut hops_used = 0usize;

        loop {
            let effective_limit = match &active_mount {
                Some(mount) => self.policy.max_symlink_hops.min(mount.max_mount_depth),
                None => self.policy.max_symlink_hops,
            };

            let maybe_symlink = find_first_symlink_prefix(fs, &current);
            let Some((link_path, remaining_suffix, node)) = maybe_symlink else {
                break;
            };

            if let Some(ref mount) = active_mount
                && !mount.allow_nested_symlinks
            {
                let err = GuardError::SymlinkDisabledInMount {
                    path: link_path.clone(),
                    mount_id: mount.mount_id.clone(),
                };
                self.record_event(
                    requested,
                    Some(link_path),
                    mode,
                    AuditEventKind::BlockedMountSymlink,
                    hops_used,
                    Some(mount.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }

            let inode_hit = node
                .canonical_inode
                .map(|inode| visited_inodes.contains(&inode))
                .unwrap_or(false);
            if visited_paths.contains(&link_path) || inode_hit {
                let mut chain = hops.clone();
                chain.push(link_path.clone());
                let err = GuardError::SymlinkLoopDetected {
                    path: requested.to_string(),
                    cycle_path: link_path.clone(),
                    chain,
                };
                self.record_event(
                    requested,
                    Some(link_path),
                    mode,
                    AuditEventKind::BlockedLoop,
                    hops_used,
                    active_mount.as_ref().map(|m| m.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }

            hops_used = hops_used.saturating_add(1);
            if hops_used > effective_limit {
                let err = GuardError::SymlinkDepthExceeded {
                    path: requested.to_string(),
                    hops: hops_used,
                    limit: effective_limit,
                };
                self.record_event(
                    requested,
                    Some(link_path),
                    mode,
                    AuditEventKind::BlockedDepthLimit,
                    hops_used,
                    active_mount.as_ref().map(|m| m.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }

            visited_paths.insert(link_path.clone());
            if let Some(inode) = node.canonical_inode {
                visited_inodes.insert(inode);
            }
            hops.push(link_path.clone());

            let raw_target = match &node.symlink_target {
                Some(target) if !target.trim().is_empty() => target.as_str(),
                _ => {
                    let err = GuardError::InvalidPath {
                        path: link_path,
                        reason: "符号链接目标为空".to_string(),
                    };
                    self.record_event(
                        requested,
                        None,
                        mode,
                        AuditEventKind::BlockedInvalidPath,
                        hops_used,
                        active_mount.as_ref().map(|m| m.mount_id.clone()),
                        err.to_string(),
                    );
                    return Err(err);
                }
            };

            if let Err(err) = self.validate_raw_input(raw_target) {
                self.record_event(
                    requested,
                    Some(link_path),
                    mode,
                    AuditEventKind::BlockedInvalidPath,
                    hops_used,
                    active_mount.as_ref().map(|m| m.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }

            let target_is_abs = is_absolute_raw_path(raw_target);
            if target_is_abs && !self.policy.allow_absolute_symlinks_inside_root {
                let err = GuardError::AbsoluteSymlinkDenied {
                    path: link_path,
                    target: raw_target.to_string(),
                };
                self.record_event(
                    requested,
                    None,
                    mode,
                    AuditEventKind::BlockedAbsoluteSymlink,
                    hops_used,
                    active_mount.as_ref().map(|m| m.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }

            let parent = parent_dir(&link_path);
            let target_resolved = match join_and_normalize(&parent, raw_target) {
                Ok(path) => path,
                Err(err) => {
                    self.record_event(
                        requested,
                        Some(link_path),
                        mode,
                        AuditEventKind::BlockedInvalidPath,
                        hops_used,
                        active_mount.as_ref().map(|m| m.mount_id.clone()),
                        err.to_string(),
                    );
                    return Err(err);
                }
            };

            let next_path = if remaining_suffix.is_empty() {
                target_resolved
            } else {
                match join_and_normalize(&target_resolved, &remaining_suffix) {
                    Ok(path) => path,
                    Err(err) => {
                        self.record_event(
                            requested,
                            Some(link_path),
                            mode,
                            AuditEventKind::BlockedInvalidPath,
                            hops_used,
                            active_mount.as_ref().map(|m| m.mount_id.clone()),
                            err.to_string(),
                        );
                        return Err(err);
                    }
                }
            };

            if let Err(err) = self.validate_normalized_limits(&next_path) {
                self.record_event(
                    requested,
                    Some(next_path),
                    mode,
                    AuditEventKind::BlockedInvalidPath,
                    hops_used,
                    active_mount.as_ref().map(|m| m.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }

            let next_mount = self
                .find_mount_by_virtual_prefix(&next_path)
                .or_else(|| self.find_mount_by_host_root(&next_path))
                .cloned();

            let inside_sandbox = is_within_root(&next_path, &self.policy.sandbox_root);
            if !inside_sandbox && next_mount.is_none() {
                let err = GuardError::SandboxEscape {
                    path: requested.to_string(),
                    target: next_path,
                    sandbox_root: self.policy.sandbox_root.clone(),
                };
                self.record_event(
                    requested,
                    None,
                    mode,
                    AuditEventKind::BlockedEscape,
                    hops_used,
                    active_mount.as_ref().map(|m| m.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }

            if let Some(ref mount) = next_mount {
                if mode == AccessMode::ReadWrite {
                    let err = GuardError::WriteToReadOnlyMount {
                        path: next_path.clone(),
                        mount_id: mount.mount_id.clone(),
                    };
                    self.record_event(
                        requested,
                        Some(next_path),
                        mode,
                        AuditEventKind::BlockedReadOnlyWrite,
                        hops_used,
                        Some(mount.mount_id.clone()),
                        err.to_string(),
                    );
                    return Err(err);
                }
                current = if is_within_root(&next_path, &mount.virtual_prefix) {
                    map_virtual_to_host(&next_path, mount)
                } else {
                    next_path
                };
                active_mount = Some(mount.clone());
            } else {
                current = next_path;
                active_mount = None;
            }
        }

        if let Some(ref mount) = active_mount {
            if mode == AccessMode::ReadWrite {
                let err = GuardError::WriteToReadOnlyMount {
                    path: current.clone(),
                    mount_id: mount.mount_id.clone(),
                };
                self.record_event(
                    requested,
                    Some(current),
                    mode,
                    AuditEventKind::BlockedReadOnlyWrite,
                    hops_used,
                    Some(mount.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }
            if !mount.matches_extension(&current) {
                let ext = extract_extension(&current).unwrap_or_else(|| "无".to_string());
                let err = GuardError::ExtensionNotAllowed {
                    path: current.clone(),
                    extension: ext,
                    reason: format!("只读挂载 {} 不允许该扩展名", mount.mount_id),
                };
                self.record_event(
                    requested,
                    Some(current),
                    mode,
                    AuditEventKind::BlockedExtension,
                    hops_used,
                    Some(mount.mount_id.clone()),
                    err.to_string(),
                );
                return Err(err);
            }
        }

        if self.policy.enforce_extension_policy
            && let Some(ext) = extract_extension(&current)
            && self.policy.denied_extensions.contains(&ext)
        {
            let err = GuardError::ExtensionNotAllowed {
                path: current.clone(),
                extension: ext,
                reason: "该扩展名命中全局禁用清单".to_string(),
            };
            self.record_event(
                requested,
                Some(current),
                mode,
                AuditEventKind::BlockedExtension,
                hops_used,
                active_mount.as_ref().map(|m| m.mount_id.clone()),
                err.to_string(),
            );
            return Err(err);
        }

        let final_kind = match fs.get(&current) {
            Some(node) => node.kind,
            None => {
                if mode == AccessMode::ReadWrite
                    && active_mount.is_none()
                    && self.policy.allow_dangling_symlinks_on_write
                {
                    SandboxEntryKind::RegularFile
                } else {
                    let err = GuardError::EntryNotFound {
                        path: current.clone(),
                    };
                    self.record_event(
                        requested,
                        Some(current),
                        mode,
                        AuditEventKind::BlockedNotFound,
                        hops_used,
                        active_mount.as_ref().map(|m| m.mount_id.clone()),
                        err.to_string(),
                    );
                    return Err(err);
                }
            }
        };

        let mount_id = active_mount.as_ref().map(|m| m.mount_id.clone());
        let read_only = active_mount.is_some();
        self.record_event(
            requested,
            Some(current.clone()),
            mode,
            AuditEventKind::Allowed,
            hops_used,
            mount_id.clone(),
            format!("路径校验通过，跳转 {} 次", hops_used),
        );

        Ok(ResolutionOutcome {
            requested_path: requested.to_string(),
            resolved_path: current,
            hops,
            mount_id,
            read_only,
            entry_kind: final_kind,
        })
    }

    pub fn audit_batch(
        &mut self,
        fs: &VirtualMediaFs,
        requests: &[(&str, AccessMode)],
    ) -> Vec<Result<ResolutionOutcome, GuardError>> {
        let mut results = Vec::with_capacity(requests.len());
        for (path, mode) in requests {
            results.push(self.resolve(fs, path, *mode));
        }
        results
    }

    fn validate_raw_input(&self, raw: &str) -> Result<(), GuardError> {
        if raw.trim().is_empty() {
            return Err(GuardError::InvalidPath {
                path: raw.to_string(),
                reason: "路径不能为空".to_string(),
            });
        }
        if raw.len() > self.policy.max_path_bytes {
            return Err(GuardError::PathTooLong {
                path: raw.to_string(),
                actual: raw.len(),
                limit: self.policy.max_path_bytes,
            });
        }
        if raw.bytes().any(|b| b == 0 || b < 0x20) {
            return Err(GuardError::InvalidPath {
                path: raw.to_string(),
                reason: "路径包含空字节或控制字符".to_string(),
            });
        }
        Ok(())
    }

    fn validate_normalized_limits(&self, normalized: &str) -> Result<(), GuardError> {
        if normalized.len() > self.policy.max_path_bytes {
            return Err(GuardError::PathTooLong {
                path: normalized.to_string(),
                actual: normalized.len(),
                limit: self.policy.max_path_bytes,
            });
        }
        let count = split_components(normalized).len();
        if count > self.policy.max_path_components {
            return Err(GuardError::TooManyComponents {
                path: normalized.to_string(),
                actual: count,
                limit: self.policy.max_path_components,
            });
        }
        Ok(())
    }

    fn find_mount_by_virtual_prefix(&self, path: &str) -> Option<&ReadOnlyMount> {
        self.policy
            .read_only_mounts
            .values()
            .filter(|mount| mount.enabled && is_within_root(path, &mount.virtual_prefix))
            .max_by_key(|mount| mount.virtual_prefix.len())
    }

    fn find_mount_by_host_root(&self, path: &str) -> Option<&ReadOnlyMount> {
        self.policy
            .read_only_mounts
            .values()
            .filter(|mount| mount.enabled && is_within_root(path, &mount.host_root))
            .max_by_key(|mount| mount.host_root.len())
    }

    #[allow(clippy::too_many_arguments)]
    fn record_event(
        &mut self,
        requested_path: &str,
        resolved_path: Option<String>,
        mode: AccessMode,
        kind: AuditEventKind,
        hops_used: usize,
        mount_id: Option<String>,
        message: String,
    ) {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.audit_log.push(AuditEvent {
            sequence,
            requested_path: requested_path.to_string(),
            resolved_path,
            mode,
            kind,
            hops_used,
            mount_id,
            message,
        });
    }
}

pub fn normalize_absolute_path(raw: &str) -> Result<String, GuardError> {
    if raw.trim().is_empty() {
        return Err(GuardError::InvalidPath {
            path: raw.to_string(),
            reason: "路径不能为空".to_string(),
        });
    }
    if raw.bytes().any(|b| b == 0 || b < 0x20) {
        return Err(GuardError::InvalidPath {
            path: raw.to_string(),
            reason: "路径包含空字节或控制字符".to_string(),
        });
    }
    let replaced = raw.replace('\\', "/");
    let mut stack: Vec<&str> = Vec::new();
    for part in replaced.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            let _ = stack.pop();
            continue;
        }
        stack.push(part);
    }
    if stack.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{}", stack.join("/")))
    }
}

pub fn join_and_normalize(base: &str, target: &str) -> Result<String, GuardError> {
    if is_absolute_raw_path(target) {
        normalize_absolute_path(target)
    } else {
        let combined = format!("{}/{}", base.trim_end_matches('/'), target);
        normalize_absolute_path(&combined)
    }
}

pub fn is_within_root(path: &str, root: &str) -> bool {
    let path_comps = split_components(path);
    let root_comps = split_components(root);
    if root_comps.len() > path_comps.len() {
        return false;
    }
    path_comps
        .iter()
        .zip(root_comps.iter())
        .all(|(lhs, rhs)| lhs == rhs)
}

fn resolve_input_against_root(raw: &str, sandbox_root: &str) -> Result<String, GuardError> {
    if is_absolute_raw_path(raw) {
        normalize_absolute_path(raw)
    } else {
        join_and_normalize(sandbox_root, raw)
    }
}

fn is_absolute_raw_path(raw: &str) -> bool {
    raw.starts_with('/') || raw.starts_with('\\')
}

fn split_components(normalized: &str) -> Vec<&str> {
    normalized
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect()
}

fn parent_dir(normalized: &str) -> String {
    let mut comps = split_components(normalized);
    if !comps.is_empty() {
        let _ = comps.pop();
    }
    if comps.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", comps.join("/"))
    }
}

fn map_virtual_to_host(candidate: &str, mount: &ReadOnlyMount) -> String {
    let cand_comps = split_components(candidate);
    let prefix_comps = split_components(&mount.virtual_prefix);
    let suffix = &cand_comps[prefix_comps.len()..];
    if suffix.is_empty() {
        mount.host_root.clone()
    } else {
        format!(
            "{}/{}",
            mount.host_root.trim_end_matches('/'),
            suffix.join("/")
        )
    }
}

fn find_first_symlink_prefix(
    fs: &VirtualMediaFs,
    path: &str,
) -> Option<(String, String, SandboxNode)> {
    let comps = split_components(path);
    let mut acc = String::new();
    for (idx, part) in comps.iter().enumerate() {
        acc.push('/');
        acc.push_str(part);
        if let Some(node) = fs.get(&acc)
            && node.kind == SandboxEntryKind::Symlink
        {
            let suffix = if idx + 1 < comps.len() {
                comps[idx + 1..].join("/")
            } else {
                String::new()
            };
            return Some((acc, suffix, node.clone()));
        }
    }
    None
}

fn extract_extension(path: &str) -> Option<String> {
    let comps = split_components(path);
    let last = comps.last()?;
    let dot_pos = last.rfind('.')?;
    if dot_pos == 0 || dot_pos + 1 >= last.len() {
        return None;
    }
    Some(last[dot_pos + 1..].to_ascii_lowercase())
}

fn normalize_extension(ext: &str) -> String {
    ext.trim().trim_start_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests;
