use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DEFAULT_AUTO_RELINK_THRESHOLD: f64 = 0.85;
const DEFAULT_SUGGEST_THRESHOLD: f64 = 0.55;
const DEFAULT_AMBIGUITY_MARGIN: f64 = 0.05;
const DEFAULT_DURATION_TOLERANCE_MS: u64 = 500;
const DEFAULT_SIZE_TOLERANCE_RATIO: f64 = 0.02;
const DEFAULT_PARTIAL_SAMPLE_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinkSpecError {
    EmptyMediaId,
    EmptyPath,
    InvalidThreshold(String),
    InvalidWeightSum,
    InvalidDuration,
    InvalidSampleRate,
    InvalidByteSize,
    DuplicateMediaId(String),
    DuplicateCandidatePath(String),
    MediaNotFound(String),
    PathTraversalDetected(String),
    EmptySearchRoot,
}

impl fmt::Display for RelinkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMediaId => write!(f, "媒体标识符不能为空"),
            Self::EmptyPath => write!(f, "文件路径不能为空"),
            Self::InvalidThreshold(name) => {
                write!(f, "匹配阈值配置无效（须在 0.0 到 1.0 之间）：{name}")
            }
            Self::InvalidWeightSum => write!(f, "模糊匹配权重之和必须大于 0"),
            Self::InvalidDuration => write!(f, "音频时长配置无效"),
            Self::InvalidSampleRate => write!(f, "音频采样率必须大于 0"),
            Self::InvalidByteSize => write!(f, "文件字节大小必须大于 0"),
            Self::DuplicateMediaId(id) => write!(f, "检测到重复的离线媒体标识符：{id}"),
            Self::DuplicateCandidatePath(path) => write!(f, "检测到重复的候选文件路径：{path}"),
            Self::MediaNotFound(id) => write!(f, "未找到指定的离线媒体条目：{id}"),
            Self::PathTraversalDetected(path) => write!(f, "路径解析检测到非法越界跳转：{path}"),
            Self::EmptySearchRoot => write!(f, "搜索根目录列表不能为空"),
        }
    }
}

impl Error for RelinkSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaContainerFormat {
    Wav,
    Flac,
    Aiff,
    Ogg,
    Mp3,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchConfidence {
    ExactFingerprint,
    HighConfidence,
    MediumConfidence,
    LowConfidence,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResolutionStrategy {
    AbsoluteDirect,
    ProjectRelative,
    PrefixSubstitution,
    ParentSiblingWalk,
    FuzzyFingerprintScan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelinkStatus {
    Linked,
    NeedsManualConfirm,
    Ambiguous,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BatchFailurePolicy {
    SkipAmbiguous,
    KeepBestScore,
    RequireManual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFingerprint {
    pub size_bytes: u64,
    pub partial_head_hash: u64,
    pub partial_tail_hash: u64,
    pub duration_ms: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: MediaContainerFormat,
}

impl MediaFingerprint {
    pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        hash
    }

    pub fn from_bytes_and_meta(
        bytes: &[u8],
        duration_ms: u64,
        sample_rate_hz: u32,
        channels: u16,
        format: MediaContainerFormat,
    ) -> Result<Self, RelinkSpecError> {
        if bytes.is_empty() {
            return Err(RelinkSpecError::InvalidByteSize);
        }
        if sample_rate_hz == 0 {
            return Err(RelinkSpecError::InvalidSampleRate);
        }
        let head_len = bytes.len().min(DEFAULT_PARTIAL_SAMPLE_LEN);
        let tail_start = bytes.len().saturating_sub(DEFAULT_PARTIAL_SAMPLE_LEN);
        let head_hash = Self::compute_fnv1a_64(&bytes[..head_len]);
        let tail_hash = Self::compute_fnv1a_64(&bytes[tail_start..]);
        Ok(Self {
            size_bytes: bytes.len() as u64,
            partial_head_hash: head_hash,
            partial_tail_hash: tail_hash,
            duration_ms,
            sample_rate_hz,
            channels,
            format,
        })
    }

    pub fn is_exact_hash_match(&self, other: &Self) -> bool {
        self.size_bytes == other.size_bytes
            && self.partial_head_hash == other.partial_head_hash
            && self.partial_tail_hash == other.partial_tail_hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineMediaEntry {
    pub media_id: String,
    pub original_path: String,
    pub relative_path: Option<String>,
    pub file_name: String,
    pub fingerprint: MediaFingerprint,
    pub required: bool,
}

impl OfflineMediaEntry {
    pub fn new(
        media_id: impl Into<String>,
        original_path: impl Into<String>,
        relative_path: Option<String>,
        fingerprint: MediaFingerprint,
        required: bool,
    ) -> Result<Self, RelinkSpecError> {
        let media_id = media_id.into();
        if media_id.trim().is_empty() {
            return Err(RelinkSpecError::EmptyMediaId);
        }
        let normalized_original = normalize_path(&original_path.into())?;
        let file_name = extract_file_name(&normalized_original)?;
        let normalized_relative = match relative_path {
            Some(rel) => Some(normalize_path(&rel)?),
            None => None,
        };
        Ok(Self {
            media_id,
            original_path: normalized_original,
            relative_path: normalized_relative,
            file_name,
            fingerprint,
            required,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateMediaFile {
    pub absolute_path: String,
    pub file_name: String,
    pub fingerprint: MediaFingerprint,
}

impl CandidateMediaFile {
    pub fn new(
        absolute_path: impl Into<String>,
        fingerprint: MediaFingerprint,
    ) -> Result<Self, RelinkSpecError> {
        let normalized = normalize_path(&absolute_path.into())?;
        let file_name = extract_file_name(&normalized)?;
        Ok(Self {
            absolute_path: normalized,
            file_name,
            fingerprint,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSubstitutionRule {
    pub old_prefix: String,
    pub new_prefix: String,
    pub case_insensitive: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FuzzyMatchWeights {
    pub fingerprint_hash_weight: f64,
    pub size_weight: f64,
    pub duration_weight: f64,
    pub name_similarity_weight: f64,
    pub path_suffix_weight: f64,
    pub metadata_weight: f64,
}

impl Default for FuzzyMatchWeights {
    fn default() -> Self {
        Self {
            fingerprint_hash_weight: 0.40,
            size_weight: 0.15,
            duration_weight: 0.15,
            name_similarity_weight: 0.15,
            path_suffix_weight: 0.10,
            metadata_weight: 0.05,
        }
    }
}

impl FuzzyMatchWeights {
    pub fn normalized(&self) -> Result<Self, RelinkSpecError> {
        let values = [
            self.fingerprint_hash_weight,
            self.size_weight,
            self.duration_weight,
            self.name_similarity_weight,
            self.path_suffix_weight,
            self.metadata_weight,
        ];
        if values.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(RelinkSpecError::InvalidWeightSum);
        }
        let sum: f64 = values.iter().sum();
        if sum <= f64::EPSILON {
            return Err(RelinkSpecError::InvalidWeightSum);
        }
        Ok(Self {
            fingerprint_hash_weight: self.fingerprint_hash_weight / sum,
            size_weight: self.size_weight / sum,
            duration_weight: self.duration_weight / sum,
            name_similarity_weight: self.name_similarity_weight / sum,
            path_suffix_weight: self.path_suffix_weight / sum,
            metadata_weight: self.metadata_weight / sum,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelinkPolicy {
    pub auto_relink_threshold: f64,
    pub suggest_threshold: f64,
    pub ambiguity_margin: f64,
    pub duration_tolerance_ms: u64,
    pub size_tolerance_ratio: f64,
    pub weights: FuzzyMatchWeights,
    pub batch_policy: BatchFailurePolicy,
    pub substitution_rules: Vec<PathSubstitutionRule>,
}

impl Default for RelinkPolicy {
    fn default() -> Self {
        Self {
            auto_relink_threshold: DEFAULT_AUTO_RELINK_THRESHOLD,
            suggest_threshold: DEFAULT_SUGGEST_THRESHOLD,
            ambiguity_margin: DEFAULT_AMBIGUITY_MARGIN,
            duration_tolerance_ms: DEFAULT_DURATION_TOLERANCE_MS,
            size_tolerance_ratio: DEFAULT_SIZE_TOLERANCE_RATIO,
            weights: FuzzyMatchWeights::default(),
            batch_policy: BatchFailurePolicy::SkipAmbiguous,
            substitution_rules: Vec::new(),
        }
    }
}

impl RelinkPolicy {
    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        if !self.auto_relink_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.auto_relink_threshold)
        {
            return Err(RelinkSpecError::InvalidThreshold(
                "自动重链接阈值".to_string(),
            ));
        }
        if !self.suggest_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.suggest_threshold)
            || self.suggest_threshold > self.auto_relink_threshold
        {
            return Err(RelinkSpecError::InvalidThreshold(
                "候选建议阈值".to_string(),
            ));
        }
        if !self.ambiguity_margin.is_finite() || !(0.0..=1.0).contains(&self.ambiguity_margin) {
            return Err(RelinkSpecError::InvalidThreshold(
                "歧义容差边界".to_string(),
            ));
        }
        if !self.size_tolerance_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.size_tolerance_ratio)
        {
            return Err(RelinkSpecError::InvalidThreshold(
                "文件大小容差比例".to_string(),
            ));
        }
        let _ = self.weights.normalized()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreBreakdown {
    pub hash_score: f64,
    pub size_score: f64,
    pub duration_score: f64,
    pub name_score: f64,
    pub path_suffix_score: f64,
    pub metadata_score: f64,
    pub total_score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateMatch {
    pub candidate_path: String,
    pub strategy: ResolutionStrategy,
    pub confidence: MatchConfidence,
    pub breakdown: ScoreBreakdown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelinkDecision {
    pub media_id: String,
    pub original_path: String,
    pub status: RelinkStatus,
    pub selected_path: Option<String>,
    pub strategy: Option<ResolutionStrategy>,
    pub top_candidates: Vec<CandidateMatch>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelinkBatchSummary {
    pub total_entries: usize,
    pub linked_count: usize,
    pub manual_confirm_count: usize,
    pub ambiguous_count: usize,
    pub missing_count: usize,
    pub decisions: BTreeMap<String, RelinkDecision>,
    pub used_target_paths: BTreeSet<String>,
}

pub fn normalize_path(raw: &str) -> Result<String, RelinkSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(RelinkSpecError::EmptyPath);
    }

    let mut replaced = String::with_capacity(trimmed.len());
    let mut prev_slash = false;
    for ch in trimmed.chars() {
        let normalized_ch = if ch == '\\' { '/' } else { ch };
        if normalized_ch == '/' {
            if !prev_slash {
                replaced.push('/');
            }
            prev_slash = true;
        } else {
            replaced.push(normalized_ch);
            prev_slash = false;
        }
    }

    let is_absolute_posix = replaced.starts_with('/');
    let mut drive_prefix: Option<String> = None;
    let rest = if replaced.len() >= 2
        && replaced.as_bytes()[0].is_ascii_alphabetic()
        && replaced.as_bytes()[1] == b':'
    {
        let drive = replaced[..2].to_ascii_uppercase();
        drive_prefix = Some(drive);
        &replaced[2..]
    } else {
        replaced.as_str()
    };

    let is_rooted = is_absolute_posix || (drive_prefix.is_some() && rest.starts_with('/'));
    let mut segments: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if let Some(last) = segments.last() {
                if *last != ".." {
                    segments.pop();
                    continue;
                }
            }
            if is_rooted {
                return Err(RelinkSpecError::PathTraversalDetected(trimmed.to_string()));
            }
            segments.push("..");
        } else {
            segments.push(seg);
        }
    }

    let joined = segments.join("/");
    let result = match drive_prefix {
        Some(drive) if is_rooted => format!("{drive}/{joined}"),
        Some(drive) if !joined.is_empty() => format!("{drive}/{joined}"),
        Some(drive) => drive,
        None if is_absolute_posix => format!("/{joined}"),
        None => joined,
    };

    if result.is_empty() {
        return Err(RelinkSpecError::EmptyPath);
    }
    Ok(result)
}

pub fn extract_file_name(path: &str) -> Result<String, RelinkSpecError> {
    let normalized = normalize_path(path)?;
    match normalized.rsplit('/').next() {
        Some(name) if !name.is_empty() && name != "." && name != ".." => Ok(name.to_string()),
        _ => Err(RelinkSpecError::EmptyPath),
    }
}

pub fn split_stem_and_ext(file_name: &str) -> (String, String) {
    match file_name.rfind('.') {
        Some(idx) if idx > 0 => (
            file_name[..idx].to_string(),
            file_name[idx + 1..].to_ascii_lowercase(),
        ),
        _ => (file_name.to_string(), String::new()),
    }
}

pub fn detect_container_format(path: &str) -> MediaContainerFormat {
    let file_name = match path.rsplit(['/', '\\']).next() {
        Some(name) => name,
        None => return MediaContainerFormat::Unknown,
    };
    let (_, ext) = split_stem_and_ext(file_name);
    match ext.as_str() {
        "wav" | "wave" | "bwf" => MediaContainerFormat::Wav,
        "flac" => MediaContainerFormat::Flac,
        "aif" | "aiff" => MediaContainerFormat::Aiff,
        "ogg" | "oga" | "opus" => MediaContainerFormat::Ogg,
        "mp3" => MediaContainerFormat::Mp3,
        _ => MediaContainerFormat::Unknown,
    }
}

pub fn strip_copy_suffix(stem: &str) -> String {
    let mut current = stem.trim().to_string();
    loop {
        let lower = current.to_ascii_lowercase();
        let mut stripped = false;
        for marker in ["_copy", "-copy", " copy", "_dup", "-dup"] {
            if lower.ends_with(marker) {
                let new_len = current.len().saturating_sub(marker.len());
                current.truncate(new_len);
                current = current.trim().to_string();
                stripped = true;
                break;
            }
        }
        if stripped {
            continue;
        }
        if current.ends_with(')') {
            if let Some(open_idx) = current.rfind('(') {
                let inner = current[open_idx + 1..current.len() - 1].trim();
                if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                    current.truncate(open_idx);
                    current = current.trim().to_string();
                    continue;
                }
            }
        }
        break;
    }
    current
}

pub fn levenshtein_distance(left: &str, right: &str) -> usize {
    let a: Vec<char> = left.chars().collect();
    let b: Vec<char> = right.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }

    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr: Vec<usize> = vec![0; b.len() + 1];

    for (i, ch_a) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, ch_b) in b.iter().enumerate() {
            let cost = usize::from(ch_a != ch_b);
            let deletion = prev[j + 1] + 1;
            let insertion = curr[j] + 1;
            let substitution = prev[j] + cost;
            curr[j + 1] = deletion.min(insertion).min(substitution);
        }
        prev.copy_from_slice(&curr);
    }
    prev[b.len()]
}

pub fn normalized_name_similarity(left_name: &str, right_name: &str) -> f64 {
    let (left_stem, _) = split_stem_and_ext(left_name);
    let (right_stem, _) = split_stem_and_ext(right_name);
    let clean_left = strip_copy_suffix(&left_stem).to_lowercase();
    let clean_right = strip_copy_suffix(&right_stem).to_lowercase();

    if clean_left == clean_right {
        return 1.0;
    }
    let max_len = clean_left.chars().count().max(clean_right.chars().count());
    if max_len == 0 {
        return 0.0;
    }
    let dist = levenshtein_distance(&clean_left, &clean_right);
    (1.0 - (dist as f64 / max_len as f64)).clamp(0.0, 1.0)
}

pub fn compute_path_suffix_overlap(orig_path: &str, candidate_path: &str) -> f64 {
    let orig_norm = match normalize_path(orig_path) {
        Ok(p) => p,
        Err(_) => return 0.0,
    };
    let cand_norm = match normalize_path(candidate_path) {
        Ok(p) => p,
        Err(_) => return 0.0,
    };

    let orig_parts: Vec<String> = orig_norm
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
        .collect();
    let cand_parts: Vec<String> = cand_norm
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
        .collect();

    if orig_parts.is_empty() || cand_parts.is_empty() {
        return 0.0;
    }

    let mut matched = 0usize;
    let max_depth = orig_parts.len().min(cand_parts.len());
    for offset in 0..max_depth {
        let orig_seg = &orig_parts[orig_parts.len() - 1 - offset];
        let cand_seg = &cand_parts[cand_parts.len() - 1 - offset];
        if orig_seg == cand_seg {
            matched += 1;
        } else {
            break;
        }
    }

    matched as f64 / max_depth as f64
}

pub fn apply_substitution_rules(
    original_path: &str,
    rules: &[PathSubstitutionRule],
) -> Option<String> {
    let orig_norm = normalize_path(original_path).ok()?;
    for rule in rules {
        let old_norm = match normalize_path(&rule.old_prefix) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let new_norm = match normalize_path(&rule.new_prefix) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let matched_len = if rule.case_insensitive {
            let orig_lower = orig_norm.to_lowercase();
            let old_lower = old_norm.to_lowercase();
            if orig_lower.starts_with(&old_lower) {
                Some(old_norm.len())
            } else {
                None
            }
        } else if orig_norm.starts_with(&old_norm) {
            Some(old_norm.len())
        } else {
            None
        };

        if let Some(prefix_len) = matched_len {
            let tail = &orig_norm[prefix_len..];
            if !tail.is_empty() && !tail.starts_with('/') && !old_norm.ends_with('/') {
                continue;
            }
            let combined = format!("{new_norm}{tail}");
            if let Ok(resolved) = normalize_path(&combined) {
                return Some(resolved);
            }
        }
    }
    None
}

pub fn resolve_relative_to_project(
    project_dir: &str,
    rel_path: &str,
) -> Result<String, RelinkSpecError> {
    let base = normalize_path(project_dir)?;
    let rel = normalize_path(rel_path)?;
    let combined = format!("{base}/{rel}");
    normalize_path(&combined)
}

pub fn score_candidate(
    entry: &OfflineMediaEntry,
    candidate: &CandidateMediaFile,
    policy: &RelinkPolicy,
) -> Result<ScoreBreakdown, RelinkSpecError> {
    policy.validate()?;
    let w = policy.weights.normalized()?;

    let orig_fp = &entry.fingerprint;
    let cand_fp = &candidate.fingerprint;

    let head_match = orig_fp.partial_head_hash == cand_fp.partial_head_hash;
    let tail_match = orig_fp.partial_tail_hash == cand_fp.partial_tail_hash;
    let hash_score = match (head_match, tail_match) {
        (true, true) => 1.0,
        (true, false) | (false, true) => 0.45,
        (false, false) => 0.0,
    };

    let size_diff = orig_fp.size_bytes.abs_diff(cand_fp.size_bytes) as f64;
    let max_size = orig_fp.size_bytes.max(cand_fp.size_bytes).max(1) as f64;
    let size_ratio = size_diff / max_size;
    let size_score = if orig_fp.size_bytes == cand_fp.size_bytes {
        1.0
    } else if size_ratio <= policy.size_tolerance_ratio && policy.size_tolerance_ratio > 0.0 {
        (1.0 - (size_ratio / policy.size_tolerance_ratio) * 0.5).clamp(0.0, 1.0)
    } else {
        (1.0 - size_ratio).max(0.0) * 0.4
    };

    let dur_diff = orig_fp.duration_ms.abs_diff(cand_fp.duration_ms);
    let duration_score = if dur_diff == 0 {
        1.0
    } else if dur_diff <= policy.duration_tolerance_ms && policy.duration_tolerance_ms > 0 {
        (1.0 - (dur_diff as f64 / policy.duration_tolerance_ms as f64) * 0.4).clamp(0.0, 1.0)
    } else {
        let max_dur = orig_fp.duration_ms.max(cand_fp.duration_ms).max(1) as f64;
        (1.0 - (dur_diff as f64 / max_dur)).max(0.0) * 0.3
    };

    let name_score = normalized_name_similarity(&entry.file_name, &candidate.file_name);
    let path_suffix_score =
        compute_path_suffix_overlap(&entry.original_path, &candidate.absolute_path);

    let mut meta_hits = 0.0;
    if orig_fp.sample_rate_hz == cand_fp.sample_rate_hz {
        meta_hits += 0.4;
    }
    if orig_fp.channels == cand_fp.channels {
        meta_hits += 0.3;
    }
    if orig_fp.format == cand_fp.format {
        meta_hits += 0.3;
    }
    let metadata_score = meta_hits;

    let total_score = (hash_score * w.fingerprint_hash_weight
        + size_score * w.size_weight
        + duration_score * w.duration_weight
        + name_score * w.name_similarity_weight
        + path_suffix_score * w.path_suffix_weight
        + metadata_score * w.metadata_weight)
        .clamp(0.0, 1.0);

    Ok(ScoreBreakdown {
        hash_score,
        size_score,
        duration_score,
        name_score,
        path_suffix_score,
        metadata_score,
        total_score,
    })
}

pub fn classify_confidence(score: f64, hash_exact: bool, policy: &RelinkPolicy) -> MatchConfidence {
    if hash_exact && score >= policy.auto_relink_threshold {
        MatchConfidence::ExactFingerprint
    } else if score >= policy.auto_relink_threshold {
        MatchConfidence::HighConfidence
    } else if score >= policy.suggest_threshold {
        MatchConfidence::MediumConfidence
    } else if score >= 0.30 {
        MatchConfidence::LowConfidence
    } else {
        MatchConfidence::Rejected
    }
}

fn determine_strategy(
    entry: &OfflineMediaEntry,
    project_dir: Option<&str>,
    candidate_path: &str,
    policy: &RelinkPolicy,
) -> ResolutionStrategy {
    if candidate_path == entry.original_path {
        return ResolutionStrategy::AbsoluteDirect;
    }
    if let (Some(proj), Some(rel)) = (project_dir, entry.relative_path.as_deref()) {
        if let Ok(resolved) = resolve_relative_to_project(proj, rel) {
            if candidate_path == resolved {
                return ResolutionStrategy::ProjectRelative;
            }
        }
    }
    if let Some(sub) = apply_substitution_rules(&entry.original_path, &policy.substitution_rules) {
        if candidate_path == sub {
            return ResolutionStrategy::PrefixSubstitution;
        }
    }
    if compute_path_suffix_overlap(&entry.original_path, candidate_path) >= 0.5 {
        return ResolutionStrategy::ParentSiblingWalk;
    }
    ResolutionStrategy::FuzzyFingerprintScan
}

pub fn relink_single_entry(
    entry: &OfflineMediaEntry,
    project_dir: Option<&str>,
    candidates: &[CandidateMediaFile],
    policy: &RelinkPolicy,
) -> Result<RelinkDecision, RelinkSpecError> {
    policy.validate()?;

    let mut seen_paths = BTreeSet::new();
    let mut matches = Vec::new();
    for cand in candidates {
        if !seen_paths.insert(cand.absolute_path.clone()) {
            return Err(RelinkSpecError::DuplicateCandidatePath(
                cand.absolute_path.clone(),
            ));
        }
        let breakdown = score_candidate(entry, cand, policy)?;
        let exact = entry.fingerprint.is_exact_hash_match(&cand.fingerprint);
        let confidence = classify_confidence(breakdown.total_score, exact, policy);
        if confidence == MatchConfidence::Rejected {
            continue;
        }
        let strategy = determine_strategy(entry, project_dir, &cand.absolute_path, policy);
        matches.push(CandidateMatch {
            candidate_path: cand.absolute_path.clone(),
            strategy,
            confidence,
            breakdown,
        });
    }

    matches.sort_by(|a, b| {
        b.breakdown
            .total_score
            .total_cmp(&a.breakdown.total_score)
            .then_with(|| a.candidate_path.cmp(&b.candidate_path))
    });

    if matches.is_empty() {
        return Ok(RelinkDecision {
            media_id: entry.media_id.clone(),
            original_path: entry.original_path.clone(),
            status: RelinkStatus::Missing,
            selected_path: None,
            strategy: None,
            top_candidates: Vec::new(),
            reason: "未发现满足最低相似度阈值的候选媒体文件".to_string(),
        });
    }

    let best = &matches[0];
    let second_close = matches.get(1).is_some_and(|second| {
        (best.breakdown.total_score - second.breakdown.total_score) <= policy.ambiguity_margin
    });

    let (status, selected_path, strategy, reason) =
        if best.breakdown.total_score < policy.suggest_threshold {
            (
                RelinkStatus::Missing,
                None,
                None,
                "候选文件综合评分低于建议阈值，已标记为缺失".to_string(),
            )
        } else if second_close {
            match policy.batch_policy {
                BatchFailurePolicy::KeepBestScore => (
                    RelinkStatus::Linked,
                    Some(best.candidate_path.clone()),
                    Some(best.strategy),
                    "存在分值接近的候选文件，按策略保留最高分结果".to_string(),
                ),
                BatchFailurePolicy::SkipAmbiguous | BatchFailurePolicy::RequireManual => (
                    RelinkStatus::Ambiguous,
                    None,
                    None,
                    "检测到多个分值接近的候选文件，需要人工确认唯一目标".to_string(),
                ),
            }
        } else if best.breakdown.total_score >= policy.auto_relink_threshold {
            match policy.batch_policy {
                BatchFailurePolicy::RequireManual => (
                    RelinkStatus::NeedsManualConfirm,
                    Some(best.candidate_path.clone()),
                    Some(best.strategy),
                    "命中高置信度候选文件，按策略等待人工确认".to_string(),
                ),
                BatchFailurePolicy::SkipAmbiguous | BatchFailurePolicy::KeepBestScore => (
                    RelinkStatus::Linked,
                    Some(best.candidate_path.clone()),
                    Some(best.strategy),
                    "命中高置信度唯一候选文件，已完成自动重链接".to_string(),
                ),
            }
        } else {
            (
                RelinkStatus::NeedsManualConfirm,
                Some(best.candidate_path.clone()),
                Some(best.strategy),
                "候选文件处于中置信度区间，建议人工确认后重链接".to_string(),
            )
        };

    let top_candidates = matches.into_iter().take(5).collect();
    Ok(RelinkDecision {
        media_id: entry.media_id.clone(),
        original_path: entry.original_path.clone(),
        status,
        selected_path,
        strategy,
        top_candidates,
        reason,
    })
}

pub fn relink_batch(
    entries: &[OfflineMediaEntry],
    project_dir: Option<&str>,
    candidates: &[CandidateMediaFile],
    policy: &RelinkPolicy,
) -> Result<RelinkBatchSummary, RelinkSpecError> {
    policy.validate()?;

    let mut seen_ids = BTreeSet::new();
    let mut decisions = BTreeMap::new();
    let mut used_target_paths = BTreeSet::new();
    let mut linked_count = 0usize;
    let mut manual_confirm_count = 0usize;
    let mut ambiguous_count = 0usize;
    let mut missing_count = 0usize;

    for entry in entries {
        if !seen_ids.insert(entry.media_id.clone()) {
            return Err(RelinkSpecError::DuplicateMediaId(entry.media_id.clone()));
        }
        let decision = relink_single_entry(entry, project_dir, candidates, policy)?;
        match decision.status {
            RelinkStatus::Linked => {
                linked_count += 1;
                if let Some(ref path) = decision.selected_path {
                    used_target_paths.insert(path.clone());
                }
            }
            RelinkStatus::NeedsManualConfirm => manual_confirm_count += 1,
            RelinkStatus::Ambiguous => ambiguous_count += 1,
            RelinkStatus::Missing => missing_count += 1,
        }
        decisions.insert(entry.media_id.clone(), decision);
    }

    Ok(RelinkBatchSummary {
        total_entries: entries.len(),
        linked_count,
        manual_confirm_count,
        ambiguous_count,
        missing_count,
        decisions,
        used_target_paths,
    })
}

pub fn build_relink_map(summary: &RelinkBatchSummary) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    for (media_id, decision) in &summary.decisions {
        if decision.status == RelinkStatus::Linked {
            if let Some(ref path) = decision.selected_path {
                result.insert(media_id.clone(), path.clone());
            }
        }
    }
    result
}

pub fn compute_missing_required_ids(
    entries: &[OfflineMediaEntry],
    summary: &RelinkBatchSummary,
) -> BTreeSet<String> {
    let mut missing = BTreeSet::new();
    for entry in entries {
        if !entry.required {
            continue;
        }
        match summary.decisions.get(&entry.media_id) {
            Some(decision) if decision.status == RelinkStatus::Linked => {}
            _ => {
                missing.insert(entry.media_id.clone());
            }
        }
    }
    missing
}

pub fn lookup_decision<'a>(
    summary: &'a RelinkBatchSummary,
    media_id: &str,
) -> Result<&'a RelinkDecision, RelinkSpecError> {
    summary
        .decisions
        .get(media_id)
        .ok_or_else(|| RelinkSpecError::MediaNotFound(media_id.to_string()))
}

pub fn validate_search_roots(roots: &[String]) -> Result<Vec<String>, RelinkSpecError> {
    if roots.is_empty() {
        return Err(RelinkSpecError::EmptySearchRoot);
    }
    let mut normalized = Vec::with_capacity(roots.len());
    for root in roots {
        normalized.push(normalize_path(root)?);
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests;
