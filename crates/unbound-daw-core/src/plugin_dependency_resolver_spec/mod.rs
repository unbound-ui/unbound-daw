use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_EXTENSION_ID_LEN: usize = 128;
const DEFAULT_MAX_DEPTH: usize = 32;
const DEFAULT_MAX_BACKTRACKS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionSemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub prerelease: Option<String>,
}

impl ExtensionSemVer {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            prerelease: None,
        }
    }

    pub fn with_prerelease(
        major: u32,
        minor: u32,
        patch: u32,
        prerelease: &str,
    ) -> Result<Self, DependencyResolverError> {
        let trimmed = prerelease.trim();
        if !is_valid_prerelease(trimmed) {
            return Err(DependencyResolverError::InvalidSemVer {
                value: format!("{major}.{minor}.{patch}-{prerelease}"),
            });
        }
        Ok(Self {
            major,
            minor,
            patch,
            prerelease: Some(trimmed.to_owned()),
        })
    }

    pub fn parse(raw: &str) -> Result<Self, DependencyResolverError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DependencyResolverError::InvalidSemVer {
                value: raw.to_owned(),
            });
        }
        let without_build = match trimmed.split_once('+') {
            Some((core, build)) => {
                if build.is_empty()
                    || !build
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
                {
                    return Err(DependencyResolverError::InvalidSemVer {
                        value: raw.to_owned(),
                    });
                }
                core
            }
            None => trimmed,
        };
        let (core, pre) = match without_build.split_once('-') {
            Some((c, p)) => {
                if !is_valid_prerelease(p) {
                    return Err(DependencyResolverError::InvalidSemVer {
                        value: raw.to_owned(),
                    });
                }
                (c, Some(p.to_owned()))
            }
            None => (without_build, None),
        };
        let mut parts = core.split('.');
        let major_s = parts
            .next()
            .ok_or_else(|| DependencyResolverError::InvalidSemVer {
                value: raw.to_owned(),
            })?;
        let minor_s = parts
            .next()
            .ok_or_else(|| DependencyResolverError::InvalidSemVer {
                value: raw.to_owned(),
            })?;
        let patch_s = parts
            .next()
            .ok_or_else(|| DependencyResolverError::InvalidSemVer {
                value: raw.to_owned(),
            })?;
        if parts.next().is_some() {
            return Err(DependencyResolverError::InvalidSemVer {
                value: raw.to_owned(),
            });
        }
        let major = parse_numeric_component(major_s, raw)?;
        let minor = parse_numeric_component(minor_s, raw)?;
        let patch = parse_numeric_component(patch_s, raw)?;
        Ok(Self {
            major,
            minor,
            patch,
            prerelease: pre,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        self.prerelease.is_some()
    }
}

fn parse_numeric_component(part: &str, raw: &str) -> Result<u32, DependencyResolverError> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DependencyResolverError::InvalidSemVer {
            value: raw.to_owned(),
        });
    }
    if part.len() > 1 && part.starts_with('0') {
        return Err(DependencyResolverError::InvalidSemVer {
            value: raw.to_owned(),
        });
    }
    part.parse::<u32>()
        .map_err(|_| DependencyResolverError::InvalidSemVer {
            value: raw.to_owned(),
        })
}

fn is_valid_prerelease(pre: &str) -> bool {
    if pre.is_empty() {
        return false;
    }
    for ident in pre.split('.') {
        if ident.is_empty() {
            return false;
        }
        if !ident
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return false;
        }
        if ident.len() > 1 && ident.starts_with('0') && ident.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    true
}

fn compare_prerelease(left: &Option<String>, right: &Option<String>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let mut ia = a.split('.');
            let mut ib = b.split('.');
            loop {
                match (ia.next(), ib.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(pa), Some(pb)) => {
                        let ord = compare_prerelease_ident(pa, pb);
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                }
            }
        }
    }
}

fn compare_prerelease_ident(a: &str, b: &str) -> Ordering {
    let a_num = a.bytes().all(|ch| ch.is_ascii_digit());
    let b_num = b.bytes().all(|ch| ch.is_ascii_digit());
    match (a_num, b_num) {
        (true, true) => match a.len().cmp(&b.len()) {
            Ordering::Equal => a.cmp(b),
            other => other,
        },
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.cmp(b),
    }
}

impl Ord for ExtensionSemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| compare_prerelease(&self.prerelease, &other.prerelease))
    }
}

impl PartialOrd for ExtensionSemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for ExtensionSemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.prerelease {
            Some(pre) => write!(f, "{}.{}.{}-{}", self.major, self.minor, self.patch, pre),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionConstraint {
    Any,
    Exact(ExtensionSemVer),
    Caret(ExtensionSemVer),
    Tilde(ExtensionSemVer),
    GreaterEq(ExtensionSemVer),
    Greater(ExtensionSemVer),
    LessEq(ExtensionSemVer),
    Less(ExtensionSemVer),
}

impl VersionConstraint {
    pub fn parse(raw: &str) -> Result<Self, DependencyResolverError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DependencyResolverError::InvalidRange {
                value: raw.to_owned(),
            });
        }
        if trimmed == "*" {
            return Ok(Self::Any);
        }
        if let Some(rest) = trimmed.strip_prefix(">=") {
            return Ok(Self::GreaterEq(parse_constraint_version(rest, raw)?));
        }
        if let Some(rest) = trimmed.strip_prefix("<=") {
            return Ok(Self::LessEq(parse_constraint_version(rest, raw)?));
        }
        if let Some(rest) = trimmed.strip_prefix('>') {
            return Ok(Self::Greater(parse_constraint_version(rest, raw)?));
        }
        if let Some(rest) = trimmed.strip_prefix('<') {
            return Ok(Self::Less(parse_constraint_version(rest, raw)?));
        }
        if let Some(rest) = trimmed.strip_prefix('^') {
            return Ok(Self::Caret(parse_constraint_version(rest, raw)?));
        }
        if let Some(rest) = trimmed.strip_prefix('~') {
            return Ok(Self::Tilde(parse_constraint_version(rest, raw)?));
        }
        if let Some(rest) = trimmed.strip_prefix('=') {
            return Ok(Self::Exact(parse_constraint_version(rest, raw)?));
        }
        Ok(Self::Exact(parse_constraint_version(trimmed, raw)?))
    }

    pub fn matches(&self, version: &ExtensionSemVer) -> bool {
        match self {
            Self::Any => true,
            Self::Exact(target) => version == target,
            Self::GreaterEq(target) => version >= target,
            Self::Greater(target) => version > target,
            Self::LessEq(target) => version <= target,
            Self::Less(target) => version < target,
            Self::Caret(target) => {
                if version < target {
                    return false;
                }
                if target.major > 0 {
                    let upper = ExtensionSemVer::new(target.major.saturating_add(1), 0, 0);
                    version < &upper
                } else if target.minor > 0 {
                    let upper = ExtensionSemVer::new(0, target.minor.saturating_add(1), 0);
                    version < &upper
                } else {
                    let upper = ExtensionSemVer::new(0, 0, target.patch.saturating_add(1));
                    version < &upper
                }
            }
            Self::Tilde(target) => {
                if version < target {
                    return false;
                }
                let upper = ExtensionSemVer::new(target.major, target.minor.saturating_add(1), 0);
                version < &upper
            }
        }
    }
}

fn parse_constraint_version(
    rest: &str,
    original: &str,
) -> Result<ExtensionSemVer, DependencyResolverError> {
    let trimmed = rest.trim();
    if trimmed.is_empty() {
        return Err(DependencyResolverError::InvalidRange {
            value: original.to_owned(),
        });
    }
    ExtensionSemVer::parse(trimmed).map_err(|_| DependencyResolverError::InvalidRange {
        value: original.to_owned(),
    })
}

impl fmt::Display for VersionConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Any => write!(f, "*"),
            Self::Exact(v) => write!(f, "={v}"),
            Self::Caret(v) => write!(f, "^{v}"),
            Self::Tilde(v) => write!(f, "~{v}"),
            Self::GreaterEq(v) => write!(f, ">={v}"),
            Self::Greater(v) => write!(f, ">{v}"),
            Self::LessEq(v) => write!(f, "<={v}"),
            Self::Less(v) => write!(f, "<{v}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRange {
    pub constraints: Vec<VersionConstraint>,
}

impl VersionRange {
    pub fn any() -> Self {
        Self {
            constraints: vec![VersionConstraint::Any],
        }
    }

    pub fn from_constraint(constraint: VersionConstraint) -> Self {
        Self {
            constraints: vec![constraint],
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DependencyResolverError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DependencyResolverError::InvalidRange {
                value: raw.to_owned(),
            });
        }
        let mut constraints = Vec::new();
        for clause in trimmed.split(',') {
            let clause_trimmed = clause.trim();
            if clause_trimmed.is_empty() {
                return Err(DependencyResolverError::InvalidRange {
                    value: raw.to_owned(),
                });
            }
            constraints.push(VersionConstraint::parse(clause_trimmed)?);
        }
        Ok(Self { constraints })
    }

    pub fn matches(&self, version: &ExtensionSemVer) -> bool {
        self.constraints.iter().all(|c| c.matches(version))
    }

    pub fn is_compatible_with(&self, other: &Self, candidates: &[ExtensionSemVer]) -> bool {
        candidates
            .iter()
            .any(|v| self.matches(v) && other.matches(v))
    }
}

impl fmt::Display for VersionRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (idx, c) in self.constraints.iter().enumerate() {
            if idx > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{c}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AbiCompatibility {
    pub major: u32,
    pub minor: u32,
}

impl AbiCompatibility {
    pub fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    pub fn is_host_compatible(&self, host_abi: &Self) -> bool {
        self.major == host_abi.major && self.minor <= host_abi.minor
    }
}

impl fmt::Display for AbiCompatibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

pub fn validate_extension_id(id: &str) -> Result<(), DependencyResolverError> {
    if id.is_empty() || id.len() > MAX_EXTENSION_ID_LEN {
        return Err(DependencyResolverError::InvalidExtensionId {
            value: id.to_owned(),
        });
    }
    if id.starts_with('.') || id.ends_with('.') || id.starts_with('-') || id.ends_with('-') {
        return Err(DependencyResolverError::InvalidExtensionId {
            value: id.to_owned(),
        });
    }
    if id.contains("..") {
        return Err(DependencyResolverError::InvalidExtensionId {
            value: id.to_owned(),
        });
    }
    if !id.bytes().all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-' || b == b'_'
    }) {
        return Err(DependencyResolverError::InvalidExtensionId {
            value: id.to_owned(),
        });
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DependencyEdge {
    pub target_id: String,
    pub range: VersionRange,
    pub optional: bool,
}

impl DependencyEdge {
    pub fn required(target_id: &str, range: VersionRange) -> Result<Self, DependencyResolverError> {
        validate_extension_id(target_id)?;
        Ok(Self {
            target_id: target_id.to_owned(),
            range,
            optional: false,
        })
    }

    pub fn optional(target_id: &str, range: VersionRange) -> Result<Self, DependencyResolverError> {
        validate_extension_id(target_id)?;
        Ok(Self {
            target_id: target_id.to_owned(),
            range,
            optional: true,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionRelease {
    pub id: String,
    pub version: ExtensionSemVer,
    pub abi: AbiCompatibility,
    pub dependencies: Vec<DependencyEdge>,
    pub conflicts: Vec<String>,
    pub yanked: bool,
}

impl ExtensionRelease {
    pub fn new(
        id: &str,
        version: ExtensionSemVer,
        abi: AbiCompatibility,
    ) -> Result<Self, DependencyResolverError> {
        validate_extension_id(id)?;
        Ok(Self {
            id: id.to_owned(),
            version,
            abi,
            dependencies: Vec::new(),
            conflicts: Vec::new(),
            yanked: false,
        })
    }

    pub fn with_dependency(mut self, edge: DependencyEdge) -> Self {
        self.dependencies.push(edge);
        self
    }

    pub fn with_conflict(mut self, conflict_id: &str) -> Result<Self, DependencyResolverError> {
        validate_extension_id(conflict_id)?;
        if !self
            .conflicts
            .iter()
            .any(|existing| existing == conflict_id)
        {
            self.conflicts.push(conflict_id.to_owned());
        }
        Ok(self)
    }

    pub fn with_yanked(mut self, yanked: bool) -> Self {
        self.yanked = yanked;
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DependencyCatalog {
    releases: BTreeMap<String, BTreeMap<ExtensionSemVer, ExtensionRelease>>,
}

impl DependencyCatalog {
    pub fn new() -> Self {
        Self {
            releases: BTreeMap::new(),
        }
    }

    pub fn register_release(
        &mut self,
        release: ExtensionRelease,
    ) -> Result<(), DependencyResolverError> {
        validate_extension_id(&release.id)?;
        for edge in &release.dependencies {
            validate_extension_id(&edge.target_id)?;
        }
        for cid in &release.conflicts {
            validate_extension_id(cid)?;
        }
        let versions = self.releases.entry(release.id.clone()).or_default();
        if versions.contains_key(&release.version) {
            return Err(DependencyResolverError::DuplicateRelease {
                id: release.id,
                version: release.version.to_string(),
            });
        }
        versions.insert(release.version.clone(), release);
        Ok(())
    }

    pub fn get_release(&self, id: &str, version: &ExtensionSemVer) -> Option<&ExtensionRelease> {
        self.releases.get(id).and_then(|map| map.get(version))
    }

    pub fn contains_extension(&self, id: &str) -> bool {
        self.releases.contains_key(id)
    }

    pub fn available_versions(&self, id: &str, include_yanked: bool) -> Vec<&ExtensionRelease> {
        match self.releases.get(id) {
            None => Vec::new(),
            Some(map) => map
                .values()
                .rev()
                .filter(|rel| include_yanked || !rel.yanked)
                .collect(),
        }
    }

    pub fn all_versions(&self, id: &str) -> Vec<ExtensionSemVer> {
        match self.releases.get(id) {
            None => Vec::new(),
            Some(map) => map.keys().cloned().collect(),
        }
    }

    pub fn release_count(&self) -> usize {
        self.releases.values().map(BTreeMap::len).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DependencyRequest {
    pub root_requirements: Vec<DependencyEdge>,
    pub host_abi: AbiCompatibility,
    pub pinned: BTreeMap<String, ExtensionSemVer>,
    pub allow_yanked: bool,
    pub max_depth: usize,
    pub max_backtracks: usize,
}

impl DependencyRequest {
    pub fn new(root_requirements: Vec<DependencyEdge>, host_abi: AbiCompatibility) -> Self {
        Self {
            root_requirements,
            host_abi,
            pinned: BTreeMap::new(),
            allow_yanked: false,
            max_depth: DEFAULT_MAX_DEPTH,
            max_backtracks: DEFAULT_MAX_BACKTRACKS,
        }
    }

    pub fn with_pin(
        mut self,
        id: &str,
        version: ExtensionSemVer,
    ) -> Result<Self, DependencyResolverError> {
        validate_extension_id(id)?;
        self.pinned.insert(id.to_owned(), version);
        Ok(self)
    }

    pub fn with_allow_yanked(mut self, allow_yanked: bool) -> Self {
        self.allow_yanked = allow_yanked;
        self
    }

    pub fn with_limits(mut self, max_depth: usize, max_backtracks: usize) -> Self {
        self.max_depth = max_depth;
        self.max_backtracks = max_backtracks;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    MissingExtension,
    NoMatchingVersion,
    IncompatibleAbi,
    VersionConflict,
    MutualExclusion,
    CircularDependency,
    DepthLimitExceeded,
    BacktrackLimitExceeded,
    PinnedMismatch,
    YankedOnly,
}

impl fmt::Display for ConflictKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::MissingExtension => "缺少扩展",
            Self::NoMatchingVersion => "无匹配版本",
            Self::IncompatibleAbi => "接口版本不兼容",
            Self::VersionConflict => "版本约束冲突",
            Self::MutualExclusion => "扩展互斥冲突",
            Self::CircularDependency => "循环依赖",
            Self::DepthLimitExceeded => "依赖深度超限",
            Self::BacktrackLimitExceeded => "回溯次数超限",
            Self::PinnedMismatch => "锁定版本不符",
            Self::YankedOnly => "仅存在已撤回版本",
        };
        write!(f, "{label}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictDetail {
    pub kind: ConflictKind,
    pub extension_id: String,
    pub required_by: Vec<String>,
    pub detail: String,
}

impl fmt::Display for ConflictDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.required_by.is_empty() {
            write!(f, "{}（{}）：{}", self.kind, self.extension_id, self.detail)
        } else {
            write!(
                f,
                "{}（{}，引入方：{}）：{}",
                self.kind,
                self.extension_id,
                self.required_by.join("、"),
                self.detail
            )
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedExtension {
    pub id: String,
    pub version: ExtensionSemVer,
    pub abi: AbiCompatibility,
    pub required_by: Vec<String>,
    pub is_direct: bool,
    pub yanked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolutionPlan {
    pub selected: BTreeMap<String, ResolvedExtension>,
    pub install_order: Vec<String>,
    pub warnings: Vec<String>,
    pub backtracks_used: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionChange {
    pub id: String,
    pub from: ExtensionSemVer,
    pub to: ExtensionSemVer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub upgraded: Vec<VersionChange>,
    pub downgraded: Vec<VersionChange>,
    pub unchanged: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependencyResolverError {
    InvalidExtensionId { value: String },
    InvalidSemVer { value: String },
    InvalidRange { value: String },
    DuplicateRelease { id: String, version: String },
    EmptyRequest,
    InvalidLimit { field: String },
    ResolutionFailed { conflicts: Vec<ConflictDetail> },
}

impl fmt::Display for DependencyResolverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidExtensionId { value } => write!(f, "扩展标识非法：{value}"),
            Self::InvalidSemVer { value } => write!(f, "语义化版本格式非法：{value}"),
            Self::InvalidRange { value } => write!(f, "版本范围表达式非法：{value}"),
            Self::DuplicateRelease { id, version } => {
                write!(f, "扩展版本重复注册：{id}@{version}")
            }
            Self::EmptyRequest => write!(f, "依赖解析请求不能为空"),
            Self::InvalidLimit { field } => write!(f, "解析限额参数非法：{field}"),
            Self::ResolutionFailed { conflicts } => {
                write!(f, "依赖解析失败，共发现 {} 处冲突：", conflicts.len())?;
                for (idx, item) in conflicts.iter().enumerate() {
                    if idx > 0 {
                        write!(f, "；")?;
                    }
                    write!(f, "{item}")?;
                }
                Ok(())
            }
        }
    }
}

impl Error for DependencyResolverError {}

struct PendingRequirement {
    target_id: String,
    range: VersionRange,
    required_by: String,
    depth: usize,
    optional: bool,
}

struct SolverState<'a> {
    catalog: &'a DependencyCatalog,
    request: &'a DependencyRequest,
    backtracks_used: usize,
    last_conflicts: Vec<ConflictDetail>,
}

impl<'a> SolverState<'a> {
    fn solve_step(
        &mut self,
        queue: &[PendingRequirement],
        selected: &mut BTreeMap<String, ResolvedExtension>,
        active_edges: &mut BTreeMap<String, Vec<String>>,
        warnings: &mut Vec<String>,
    ) -> Result<bool, DependencyResolverError> {
        let Some((current, rest)) = queue.split_first() else {
            return Ok(true);
        };

        if current.depth > self.request.max_depth {
            self.last_conflicts.push(ConflictDetail {
                kind: ConflictKind::DepthLimitExceeded,
                extension_id: current.target_id.clone(),
                required_by: vec![current.required_by.clone()],
                detail: format!("超过最大解析深度 {}", self.request.max_depth),
            });
            return Ok(false);
        }

        if let Some(existing) = selected.get(&current.target_id).cloned() {
            if !current.range.matches(&existing.version) {
                if current.optional {
                    warnings.push(format!(
                        "可选依赖 {} 所需版本范围 {} 与已选版本 {} 冲突，已跳过",
                        current.target_id, current.range, existing.version
                    ));
                    return self.solve_step(rest, selected, active_edges, warnings);
                }
                self.last_conflicts.push(ConflictDetail {
                    kind: ConflictKind::VersionConflict,
                    extension_id: current.target_id.clone(),
                    required_by: vec![current.required_by.clone()],
                    detail: format!(
                        "已选版本 {} 不满足所需范围 {}",
                        existing.version, current.range
                    ),
                });
                return Ok(false);
            }
            if let Some(entry) = selected.get_mut(&current.target_id) {
                if !entry.required_by.iter().any(|r| r == &current.required_by) {
                    entry.required_by.push(current.required_by.clone());
                }
                if current.depth == 0 {
                    entry.is_direct = true;
                }
            }
            return self.solve_step(rest, selected, active_edges, warnings);
        }

        if !self.catalog.contains_extension(&current.target_id) {
            if current.optional {
                warnings.push(format!(
                    "可选依赖 {} 在目录中不存在，已跳过",
                    current.target_id
                ));
                return self.solve_step(rest, selected, active_edges, warnings);
            }
            self.last_conflicts.push(ConflictDetail {
                kind: ConflictKind::MissingExtension,
                extension_id: current.target_id.clone(),
                required_by: vec![current.required_by.clone()],
                detail: "扩展目录中未找到对应条目".to_owned(),
            });
            return Ok(false);
        }

        let (candidates, rejection) = self.collect_candidates(current);
        if candidates.is_empty() {
            if current.optional {
                warnings.push(format!(
                    "可选依赖 {} 无可用兼容版本，已跳过",
                    current.target_id
                ));
                return self.solve_step(rest, selected, active_edges, warnings);
            }
            if let Some(conflict) = rejection {
                self.last_conflicts.push(conflict);
            }
            return Ok(false);
        }

        for candidate in candidates {
            if let Some(conflict) = check_mutual_exclusion(candidate, selected) {
                self.last_conflicts.push(conflict);
                self.record_backtrack()?;
                continue;
            }

            let saved_selected = selected.clone();
            let saved_edges = active_edges.clone();
            let saved_warnings = warnings.clone();

            let mut required_by = Vec::new();
            if current.depth > 0 {
                required_by.push(current.required_by.clone());
            } else {
                required_by.push("根请求".to_owned());
            }

            selected.insert(
                candidate.id.clone(),
                ResolvedExtension {
                    id: candidate.id.clone(),
                    version: candidate.version.clone(),
                    abi: candidate.abi,
                    required_by,
                    is_direct: current.depth == 0,
                    yanked: candidate.yanked,
                },
            );
            if candidate.yanked {
                warnings.push(format!(
                    "扩展 {}@{} 已被标记撤回，因允许撤回版本而被选中",
                    candidate.id, candidate.version
                ));
            }

            let deps_entry = active_edges.entry(candidate.id.clone()).or_default();
            let mut next_queue = Vec::with_capacity(rest.len() + candidate.dependencies.len());
            next_queue.extend(rest.iter().map(|item| PendingRequirement {
                target_id: item.target_id.clone(),
                range: item.range.clone(),
                required_by: item.required_by.clone(),
                depth: item.depth,
                optional: item.optional,
            }));
            for dep in &candidate.dependencies {
                if !dep.optional && !deps_entry.iter().any(|t| t == &dep.target_id) {
                    deps_entry.push(dep.target_id.clone());
                }
                next_queue.push(PendingRequirement {
                    target_id: dep.target_id.clone(),
                    range: dep.range.clone(),
                    required_by: format!("{}@{}", candidate.id, candidate.version),
                    depth: current.depth + 1,
                    optional: dep.optional,
                });
            }

            if let Some(cycle) = detect_cycle(active_edges) {
                self.last_conflicts.push(ConflictDetail {
                    kind: ConflictKind::CircularDependency,
                    extension_id: candidate.id.clone(),
                    required_by: vec![current.required_by.clone()],
                    detail: format!("检测到循环依赖链路：{}", cycle.join(" -> ")),
                });
                *selected = saved_selected;
                *active_edges = saved_edges;
                *warnings = saved_warnings;
                self.record_backtrack()?;
                continue;
            }

            if self.solve_step(&next_queue, selected, active_edges, warnings)? {
                return Ok(true);
            }

            *selected = saved_selected;
            *active_edges = saved_edges;
            *warnings = saved_warnings;
            self.record_backtrack()?;
        }

        Ok(false)
    }

    fn record_backtrack(&mut self) -> Result<(), DependencyResolverError> {
        self.backtracks_used += 1;
        if self.backtracks_used > self.request.max_backtracks {
            return Err(DependencyResolverError::ResolutionFailed {
                conflicts: vec![ConflictDetail {
                    kind: ConflictKind::BacktrackLimitExceeded,
                    extension_id: "解析器".to_owned(),
                    required_by: Vec::new(),
                    detail: format!("已超过最大回溯上限 {}", self.request.max_backtracks),
                }],
            });
        }
        Ok(())
    }

    fn collect_candidates(
        &self,
        req: &PendingRequirement,
    ) -> (Vec<&'a ExtensionRelease>, Option<ConflictDetail>) {
        let all_with_yanked = self.catalog.available_versions(&req.target_id, true);
        if all_with_yanked.is_empty() {
            return (
                Vec::new(),
                Some(ConflictDetail {
                    kind: ConflictKind::MissingExtension,
                    extension_id: req.target_id.clone(),
                    required_by: vec![req.required_by.clone()],
                    detail: "扩展目录中未找到任何发布版本".to_owned(),
                }),
            );
        }

        if let Some(pinned_ver) = self.request.pinned.get(&req.target_id) {
            if !req.range.matches(pinned_ver) {
                return (
                    Vec::new(),
                    Some(ConflictDetail {
                        kind: ConflictKind::PinnedMismatch,
                        extension_id: req.target_id.clone(),
                        required_by: vec![req.required_by.clone()],
                        detail: format!("锁定版本 {pinned_ver} 不满足范围 {}", req.range),
                    }),
                );
            }
            let Some(rel) = self.catalog.get_release(&req.target_id, pinned_ver) else {
                return (
                    Vec::new(),
                    Some(ConflictDetail {
                        kind: ConflictKind::PinnedMismatch,
                        extension_id: req.target_id.clone(),
                        required_by: vec![req.required_by.clone()],
                        detail: format!("锁定版本 {pinned_ver} 在目录中不存在"),
                    }),
                );
            };
            if rel.yanked && !self.request.allow_yanked {
                return (
                    Vec::new(),
                    Some(ConflictDetail {
                        kind: ConflictKind::YankedOnly,
                        extension_id: req.target_id.clone(),
                        required_by: vec![req.required_by.clone()],
                        detail: format!("锁定版本 {pinned_ver} 已被撤回"),
                    }),
                );
            }
            if !rel.abi.is_host_compatible(&self.request.host_abi) {
                return (
                    Vec::new(),
                    Some(ConflictDetail {
                        kind: ConflictKind::IncompatibleAbi,
                        extension_id: req.target_id.clone(),
                        required_by: vec![req.required_by.clone()],
                        detail: format!(
                            "锁定版本 {pinned_ver} 的接口版本 {} 与宿主 {} 不兼容",
                            rel.abi, self.request.host_abi
                        ),
                    }),
                );
            }
            return (vec![rel], None);
        }

        let range_matched: Vec<&ExtensionRelease> = all_with_yanked
            .into_iter()
            .filter(|rel| req.range.matches(&rel.version))
            .collect();
        if range_matched.is_empty() {
            return (
                Vec::new(),
                Some(ConflictDetail {
                    kind: ConflictKind::NoMatchingVersion,
                    extension_id: req.target_id.clone(),
                    required_by: vec![req.required_by.clone()],
                    detail: format!("未找到满足范围 {} 的版本", req.range),
                }),
            );
        }

        let yanked_filtered: Vec<&ExtensionRelease> = range_matched
            .iter()
            .copied()
            .filter(|rel| self.request.allow_yanked || !rel.yanked)
            .collect();
        if yanked_filtered.is_empty() {
            return (
                Vec::new(),
                Some(ConflictDetail {
                    kind: ConflictKind::YankedOnly,
                    extension_id: req.target_id.clone(),
                    required_by: vec![req.required_by.clone()],
                    detail: format!("满足范围 {} 的版本均已撤回", req.range),
                }),
            );
        }

        let abi_filtered: Vec<&ExtensionRelease> = yanked_filtered
            .into_iter()
            .filter(|rel| rel.abi.is_host_compatible(&self.request.host_abi))
            .collect();
        if abi_filtered.is_empty() {
            return (
                Vec::new(),
                Some(ConflictDetail {
                    kind: ConflictKind::IncompatibleAbi,
                    extension_id: req.target_id.clone(),
                    required_by: vec![req.required_by.clone()],
                    detail: format!(
                        "候选版本的接口版本均与宿主 {} 不兼容",
                        self.request.host_abi
                    ),
                }),
            );
        }

        (abi_filtered, None)
    }
}

fn check_mutual_exclusion(
    candidate: &ExtensionRelease,
    selected: &BTreeMap<String, ResolvedExtension>,
) -> Option<ConflictDetail> {
    for cid in &candidate.conflicts {
        if let Some(existing) = selected.get(cid) {
            return Some(ConflictDetail {
                kind: ConflictKind::MutualExclusion,
                extension_id: candidate.id.clone(),
                required_by: vec![format!("{}@{}", existing.id, existing.version)],
                detail: format!(
                    "{}@{} 声明与已选扩展 {}@{} 互斥",
                    candidate.id, candidate.version, existing.id, existing.version
                ),
            });
        }
    }
    None
}

fn detect_cycle(edges: &BTreeMap<String, Vec<String>>) -> Option<Vec<String>> {
    let mut visited = BTreeSet::new();
    let mut on_stack = BTreeSet::new();
    let mut stack = Vec::new();
    for node in edges.keys() {
        if visited.contains(node) {
            continue;
        }
        if let Some(cycle) = dfs_cycle(node, edges, &mut visited, &mut on_stack, &mut stack) {
            return Some(cycle);
        }
    }
    None
}

fn dfs_cycle(
    node: &String,
    edges: &BTreeMap<String, Vec<String>>,
    visited: &mut BTreeSet<String>,
    on_stack: &mut BTreeSet<String>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    visited.insert(node.clone());
    on_stack.insert(node.clone());
    stack.push(node.clone());
    if let Some(neighbors) = edges.get(node) {
        for next in neighbors {
            if !visited.contains(next) {
                if let Some(cycle) = dfs_cycle(next, edges, visited, on_stack, stack) {
                    return Some(cycle);
                }
            } else if on_stack.contains(next) {
                let start = stack.iter().position(|n| n == next).unwrap_or(0);
                let mut cycle = stack[start..].to_vec();
                cycle.push(next.clone());
                return Some(cycle);
            }
        }
    }
    stack.pop();
    on_stack.remove(node);
    None
}

fn topological_install_order(
    selected: &BTreeMap<String, ResolvedExtension>,
    catalog: &DependencyCatalog,
) -> Vec<String> {
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for id in selected.keys() {
        in_degree.entry(id.clone()).or_insert(0);
        dependents.entry(id.clone()).or_default();
    }

    for (id, resolved) in selected {
        if let Some(release) = catalog.get_release(id, &resolved.version) {
            for dep in &release.dependencies {
                if selected.contains_key(&dep.target_id) {
                    *in_degree.entry(id.clone()).or_insert(0) += 1;
                    dependents
                        .entry(dep.target_id.clone())
                        .or_default()
                        .push(id.clone());
                }
            }
        }
    }

    let mut ready: BTreeSet<String> = in_degree
        .iter()
        .filter(|&(_, deg)| *deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order = Vec::with_capacity(selected.len());

    while let Some(node) = ready.pop_first() {
        order.push(node.clone());
        if let Some(children) = dependents.get(&node) {
            for child in children {
                if let Some(deg) = in_degree.get_mut(child) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(child.clone());
                    }
                }
            }
        }
    }

    order
}

pub struct ExtensionDependencyResolver;

impl ExtensionDependencyResolver {
    pub fn resolve(
        catalog: &DependencyCatalog,
        request: &DependencyRequest,
    ) -> Result<ResolutionPlan, DependencyResolverError> {
        if request.root_requirements.is_empty() {
            return Err(DependencyResolverError::EmptyRequest);
        }
        if request.max_depth == 0 {
            return Err(DependencyResolverError::InvalidLimit {
                field: "最大解析深度".to_owned(),
            });
        }
        if request.max_backtracks == 0 {
            return Err(DependencyResolverError::InvalidLimit {
                field: "最大回溯次数".to_owned(),
            });
        }
        for edge in &request.root_requirements {
            validate_extension_id(&edge.target_id)?;
        }
        for id in request.pinned.keys() {
            validate_extension_id(id)?;
        }

        let initial_queue: Vec<PendingRequirement> = request
            .root_requirements
            .iter()
            .map(|edge| PendingRequirement {
                target_id: edge.target_id.clone(),
                range: edge.range.clone(),
                required_by: "根请求".to_owned(),
                depth: 0,
                optional: edge.optional,
            })
            .collect();

        let mut solver = SolverState {
            catalog,
            request,
            backtracks_used: 0,
            last_conflicts: Vec::new(),
        };
        let mut selected = BTreeMap::new();
        let mut active_edges = BTreeMap::new();
        let mut warnings = Vec::new();

        let ok = solver.solve_step(
            &initial_queue,
            &mut selected,
            &mut active_edges,
            &mut warnings,
        )?;
        if !ok {
            let conflicts = if solver.last_conflicts.is_empty() {
                vec![ConflictDetail {
                    kind: ConflictKind::NoMatchingVersion,
                    extension_id: "未知".to_owned(),
                    required_by: Vec::new(),
                    detail: "未能找到满足全部依赖约束的组合".to_owned(),
                }]
            } else {
                deduplicate_conflicts(solver.last_conflicts)
            };
            return Err(DependencyResolverError::ResolutionFailed { conflicts });
        }

        let install_order = topological_install_order(&selected, catalog);
        Ok(ResolutionPlan {
            selected,
            install_order,
            warnings,
            backtracks_used: solver.backtracks_used,
        })
    }

    pub fn detect_conflicts(
        catalog: &DependencyCatalog,
        installed: &BTreeMap<String, ExtensionSemVer>,
        host_abi: &AbiCompatibility,
    ) -> Vec<ConflictDetail> {
        let mut conflicts = Vec::new();
        let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for (id, version) in installed {
            let Some(release) = catalog.get_release(id, version) else {
                conflicts.push(ConflictDetail {
                    kind: ConflictKind::MissingExtension,
                    extension_id: id.clone(),
                    required_by: Vec::new(),
                    detail: format!("已安装版本 {id}@{version} 在目录中不存在"),
                });
                continue;
            };

            if !release.abi.is_host_compatible(host_abi) {
                conflicts.push(ConflictDetail {
                    kind: ConflictKind::IncompatibleAbi,
                    extension_id: id.clone(),
                    required_by: Vec::new(),
                    detail: format!("接口版本 {} 与当前宿主 {} 不兼容", release.abi, host_abi),
                });
            }

            for cid in &release.conflicts {
                if let Some(other_ver) = installed.get(cid) {
                    conflicts.push(ConflictDetail {
                        kind: ConflictKind::MutualExclusion,
                        extension_id: id.clone(),
                        required_by: vec![format!("{cid}@{other_ver}")],
                        detail: format!("{id}@{version} 与已安装扩展 {cid}@{other_ver} 互斥"),
                    });
                }
            }

            let dep_list = edges.entry(id.clone()).or_default();
            for dep in &release.dependencies {
                match installed.get(&dep.target_id) {
                    None => {
                        if !dep.optional {
                            conflicts.push(ConflictDetail {
                                kind: ConflictKind::MissingExtension,
                                extension_id: dep.target_id.clone(),
                                required_by: vec![format!("{id}@{version}")],
                                detail: format!("缺少必需依赖，要求范围 {}", dep.range),
                            });
                        }
                    }
                    Some(inst_ver) => {
                        if !dep.optional {
                            dep_list.push(dep.target_id.clone());
                        }
                        if !dep.range.matches(inst_ver) {
                            conflicts.push(ConflictDetail {
                                kind: ConflictKind::VersionConflict,
                                extension_id: dep.target_id.clone(),
                                required_by: vec![format!("{id}@{version}")],
                                detail: format!(
                                    "已安装版本 {inst_ver} 不满足所需范围 {}",
                                    dep.range
                                ),
                            });
                        }
                    }
                }
            }
        }

        if let Some(cycle) = detect_cycle(&edges) {
            conflicts.push(ConflictDetail {
                kind: ConflictKind::CircularDependency,
                extension_id: cycle.first().cloned().unwrap_or_default(),
                required_by: Vec::new(),
                detail: format!("已安装扩展存在循环依赖：{}", cycle.join(" -> ")),
            });
        }

        deduplicate_conflicts(conflicts)
    }

    pub fn diff_plans(before: &ResolutionPlan, after: &ResolutionPlan) -> PlanDiff {
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut upgraded = Vec::new();
        let mut downgraded = Vec::new();
        let mut unchanged = Vec::new();

        for (id, prev) in &before.selected {
            match after.selected.get(id) {
                None => removed.push(id.clone()),
                Some(next) => match next.version.cmp(&prev.version) {
                    Ordering::Greater => upgraded.push(VersionChange {
                        id: id.clone(),
                        from: prev.version.clone(),
                        to: next.version.clone(),
                    }),
                    Ordering::Less => downgraded.push(VersionChange {
                        id: id.clone(),
                        from: prev.version.clone(),
                        to: next.version.clone(),
                    }),
                    Ordering::Equal => unchanged.push(id.clone()),
                },
            }
        }

        for id in after.selected.keys() {
            if !before.selected.contains_key(id) {
                added.push(id.clone());
            }
        }

        PlanDiff {
            added,
            removed,
            upgraded,
            downgraded,
            unchanged,
        }
    }
}

fn deduplicate_conflicts(items: Vec<ConflictDetail>) -> Vec<ConflictDetail> {
    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for item in items {
        let key = format!("{}|{}|{}", item.kind, item.extension_id, item.detail);
        if seen.insert(key) {
            unique.push(item);
        }
    }
    unique
}
