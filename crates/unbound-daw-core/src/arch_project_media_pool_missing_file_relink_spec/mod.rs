use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MediaAssetKind {
    Audio,
    Midi,
    Video,
    ImpulseResponse,
    SamplerInstrument,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RelinkMatchStrategy {
    ExactFingerprint,
    PartialHashAndSize,
    FilenameAndDuration,
    FilenameOnlyFallback,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RelinkCandidateStatus {
    ExactMatch,
    ProbableMatch,
    AmbiguousMatch,
    RejectedMismatch,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RelinkOperationStatus {
    Pending,
    Linked,
    Skipped,
    Conflict,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RelinkError {
    EmptyAssetId,
    EmptyOriginalPath,
    EmptyCandidatePath,
    InvalidByteSize,
    InvalidDuration,
    InvalidSampleRate,
    InvalidChannels,
    InvalidThreshold,
    InvalidBatchLimit,
    EmptySearchRoots,
    DuplicateAssetId(String),
    DuplicateSearchRoot(String),
    AssetNotFound(String),
    AssetAlreadyResolved(String),
    CandidateNotFound(String),
    AmbiguousCandidates { asset_id: String, count: usize },
    InvalidFingerprint(String),
    PathTraversalRejected(String),
    CandidateOutsideSearchRoots(String),
}

impl fmt::Display for RelinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAssetId => write!(f, "素材标识不能为空"),
            Self::EmptyOriginalPath => write!(f, "原始路径不能为空"),
            Self::EmptyCandidatePath => write!(f, "候选路径不能为空"),
            Self::InvalidByteSize => write!(f, "文件字节大小必须大于零"),
            Self::InvalidDuration => write!(f, "素材时长必须大于零毫秒"),
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidChannels => write!(f, "声道数必须大于零"),
            Self::InvalidThreshold => write!(f, "置信度阈值必须在 0 到 100 之间"),
            Self::InvalidBatchLimit => write!(f, "单素材最大候选数量必须大于零"),
            Self::EmptySearchRoots => write!(f, "搜索根目录集合不能为空"),
            Self::DuplicateAssetId(id) => write!(f, "重复的缺失素材标识: {}", id),
            Self::DuplicateSearchRoot(root) => write!(f, "重复的搜索根目录: {}", root),
            Self::AssetNotFound(id) => write!(f, "未找到指定素材: {}", id),
            Self::AssetAlreadyResolved(id) => write!(f, "素材已完成重链接或跳过处理: {}", id),
            Self::CandidateNotFound(path) => write!(f, "候选文件不存在于索引中: {}", path),
            Self::AmbiguousCandidates { asset_id, count } => {
                write!(
                    f,
                    "素材 {} 命中 {} 个同等置信度候选，存在歧义",
                    asset_id, count
                )
            }
            Self::InvalidFingerprint(detail) => write!(f, "无效的素材指纹: {}", detail),
            Self::PathTraversalRejected(path) => write!(f, "拒绝包含越级目录跳转的路径: {}", path),
            Self::CandidateOutsideSearchRoots(path) => {
                write!(f, "候选路径不在已登记的搜索根目录内: {}", path)
            }
        }
    }
}

impl Error for RelinkError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MediaFingerprint {
    pub byte_size: u64,
    pub full_sha256_hex: String,
    pub head_hash_hex: String,
    pub tail_hash_hex: String,
    pub duration_ms: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
}

impl MediaFingerprint {
    pub fn validate(&self) -> Result<(), RelinkError> {
        if self.byte_size == 0 {
            return Err(RelinkError::InvalidByteSize);
        }
        if self.duration_ms == 0 {
            return Err(RelinkError::InvalidDuration);
        }
        if self.sample_rate_hz == 0 {
            return Err(RelinkError::InvalidSampleRate);
        }
        if self.channel_count == 0 {
            return Err(RelinkError::InvalidChannels);
        }
        validate_hex_digest("完整 SHA-256", &self.full_sha256_hex, 64)?;
        validate_hex_digest("头部哈希", &self.head_hash_hex, 16)?;
        validate_hex_digest("尾部哈希", &self.tail_hash_hex, 16)?;
        Ok(())
    }

    pub fn is_exact_match(&self, other: &Self) -> bool {
        self.byte_size == other.byte_size
            && self
                .full_sha256_hex
                .eq_ignore_ascii_case(&other.full_sha256_hex)
    }

    pub fn is_partial_match(&self, other: &Self) -> bool {
        self.byte_size == other.byte_size
            && self
                .head_hash_hex
                .eq_ignore_ascii_case(&other.head_hash_hex)
            && self
                .tail_hash_hex
                .eq_ignore_ascii_case(&other.tail_hash_hex)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MissingMediaEntry {
    pub asset_id: String,
    pub display_name: String,
    pub kind: MediaAssetKind,
    pub original_path: String,
    pub normalized_filename: String,
    pub fingerprint: MediaFingerprint,
    pub reference_count: usize,
    pub is_missing: bool,
}

impl MissingMediaEntry {
    pub fn new(
        asset_id: &str,
        display_name: &str,
        kind: MediaAssetKind,
        original_path: &str,
        fingerprint: MediaFingerprint,
        reference_count: usize,
    ) -> Result<Self, RelinkError> {
        let trimmed_id = asset_id.trim();
        if trimmed_id.is_empty() {
            return Err(RelinkError::EmptyAssetId);
        }
        let normalized_path = normalize_media_path(original_path, true)?;
        fingerprint.validate()?;
        let normalized_filename = extract_filename_lower(&normalized_path);
        let final_display = if display_name.trim().is_empty() {
            normalized_filename.clone()
        } else {
            display_name.trim().to_string()
        };
        Ok(Self {
            asset_id: trimmed_id.to_string(),
            display_name: final_display,
            kind,
            original_path: normalized_path,
            normalized_filename,
            fingerprint,
            reference_count,
            is_missing: true,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateFileRecord {
    pub candidate_path: String,
    pub normalized_filename: String,
    pub kind: MediaAssetKind,
    pub fingerprint: MediaFingerprint,
    pub last_modified_epoch_secs: u64,
}

impl CandidateFileRecord {
    pub fn new(
        candidate_path: &str,
        kind: MediaAssetKind,
        fingerprint: MediaFingerprint,
        last_modified_epoch_secs: u64,
    ) -> Result<Self, RelinkError> {
        let normalized_path = normalize_media_path(candidate_path, false)?;
        fingerprint.validate()?;
        let normalized_filename = extract_filename_lower(&normalized_path);
        Ok(Self {
            candidate_path: normalized_path,
            normalized_filename,
            kind,
            fingerprint,
            last_modified_epoch_secs,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelinkPolicy {
    pub allow_partial_hash: bool,
    pub allow_filename_duration: bool,
    pub allow_filename_only: bool,
    pub min_confidence_score: u32,
    pub duration_tolerance_ms: u64,
    pub auto_link_unique_probable: bool,
    pub max_candidates_per_asset: usize,
    pub reject_ambiguous_auto_link: bool,
}

impl RelinkPolicy {
    pub fn default_strict() -> Self {
        Self {
            allow_partial_hash: true,
            allow_filename_duration: false,
            allow_filename_only: false,
            min_confidence_score: 90,
            duration_tolerance_ms: 0,
            auto_link_unique_probable: false,
            max_candidates_per_asset: 8,
            reject_ambiguous_auto_link: true,
        }
    }

    pub fn default_balanced() -> Self {
        Self {
            allow_partial_hash: true,
            allow_filename_duration: true,
            allow_filename_only: false,
            min_confidence_score: 75,
            duration_tolerance_ms: 50,
            auto_link_unique_probable: true,
            max_candidates_per_asset: 16,
            reject_ambiguous_auto_link: true,
        }
    }

    pub fn validate(&self) -> Result<(), RelinkError> {
        if self.min_confidence_score > 100 {
            return Err(RelinkError::InvalidThreshold);
        }
        if self.max_candidates_per_asset == 0 {
            return Err(RelinkError::InvalidBatchLimit);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatchEvaluation {
    pub candidate_path: String,
    pub strategy: RelinkMatchStrategy,
    pub status: RelinkCandidateStatus,
    pub confidence_score: u32,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetRelinkDecision {
    pub asset_id: String,
    pub status: RelinkOperationStatus,
    pub selected_path: Option<String>,
    pub selected_strategy: Option<RelinkMatchStrategy>,
    pub confidence_score: Option<u32>,
    pub candidates: Vec<MatchEvaluation>,
    pub message: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RelinkPlanSummary {
    pub total_missing: usize,
    pub linked_count: usize,
    pub conflict_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub exact_match_count: usize,
    pub probable_match_count: usize,
    pub total_references_recovered: usize,
    pub total_references_unresolved: usize,
}

#[derive(Clone, Debug)]
pub struct MediaPoolRelinkPlanner {
    search_roots: BTreeSet<String>,
    missing_entries: BTreeMap<String, MissingMediaEntry>,
    candidates: Vec<CandidateFileRecord>,
    policy: RelinkPolicy,
    resolved_decisions: BTreeMap<String, AssetRelinkDecision>,
}

impl MediaPoolRelinkPlanner {
    pub fn new(policy: RelinkPolicy) -> Result<Self, RelinkError> {
        policy.validate()?;
        Ok(Self {
            search_roots: BTreeSet::new(),
            missing_entries: BTreeMap::new(),
            candidates: Vec::new(),
            policy,
            resolved_decisions: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &RelinkPolicy {
        &self.policy
    }

    pub fn search_roots(&self) -> &BTreeSet<String> {
        &self.search_roots
    }

    pub fn missing_count(&self) -> usize {
        self.missing_entries.len()
    }

    pub fn candidate_count(&self) -> usize {
        self.candidates.len()
    }

    pub fn add_search_root(&mut self, root: &str) -> Result<(), RelinkError> {
        let normalized = normalize_media_path(root, false)?;
        let cleaned = normalized.trim_end_matches('/').to_string();
        if cleaned.is_empty() {
            return Err(RelinkError::EmptyCandidatePath);
        }
        if !self.search_roots.insert(cleaned.clone()) {
            return Err(RelinkError::DuplicateSearchRoot(cleaned));
        }
        Ok(())
    }

    pub fn register_missing_entry(&mut self, entry: MissingMediaEntry) -> Result<(), RelinkError> {
        if self.missing_entries.contains_key(&entry.asset_id) {
            return Err(RelinkError::DuplicateAssetId(entry.asset_id));
        }
        self.missing_entries.insert(entry.asset_id.clone(), entry);
        Ok(())
    }

    pub fn index_candidate(&mut self, candidate: CandidateFileRecord) -> Result<(), RelinkError> {
        if self.search_roots.is_empty() {
            return Err(RelinkError::EmptySearchRoots);
        }
        if !is_within_search_roots(&candidate.candidate_path, &self.search_roots) {
            return Err(RelinkError::CandidateOutsideSearchRoots(
                candidate.candidate_path,
            ));
        }
        self.candidates.push(candidate);
        Ok(())
    }

    pub fn clear_candidates(&mut self) {
        self.candidates.clear();
    }

    pub fn evaluate_candidate(
        &self,
        entry: &MissingMediaEntry,
        candidate: &CandidateFileRecord,
    ) -> MatchEvaluation {
        if entry.kind != candidate.kind {
            return MatchEvaluation {
                candidate_path: candidate.candidate_path.clone(),
                strategy: RelinkMatchStrategy::FilenameOnlyFallback,
                status: RelinkCandidateStatus::RejectedMismatch,
                confidence_score: 0,
                reason: String::from("素材类型不匹配"),
            };
        }

        let filename_match = entry.normalized_filename == candidate.normalized_filename;
        let sample_rate_match =
            entry.fingerprint.sample_rate_hz == candidate.fingerprint.sample_rate_hz;
        let channel_match = entry.fingerprint.channel_count == candidate.fingerprint.channel_count;
        let duration_diff = entry
            .fingerprint
            .duration_ms
            .abs_diff(candidate.fingerprint.duration_ms);

        if entry.fingerprint.is_exact_match(&candidate.fingerprint) {
            let score = compute_deterministic_score(
                RelinkMatchStrategy::ExactFingerprint,
                sample_rate_match,
                channel_match,
                filename_match,
                duration_diff,
                self.policy.duration_tolerance_ms,
            );
            return MatchEvaluation {
                candidate_path: candidate.candidate_path.clone(),
                strategy: RelinkMatchStrategy::ExactFingerprint,
                status: RelinkCandidateStatus::ExactMatch,
                confidence_score: score,
                reason: String::from("字节大小与完整 SHA-256 指纹完全一致"),
            };
        }

        if self.policy.allow_partial_hash
            && entry.fingerprint.is_partial_match(&candidate.fingerprint)
        {
            let score = compute_deterministic_score(
                RelinkMatchStrategy::PartialHashAndSize,
                sample_rate_match,
                channel_match,
                filename_match,
                duration_diff,
                self.policy.duration_tolerance_ms,
            );
            let status = if score >= self.policy.min_confidence_score {
                RelinkCandidateStatus::ProbableMatch
            } else {
                RelinkCandidateStatus::RejectedMismatch
            };
            return MatchEvaluation {
                candidate_path: candidate.candidate_path.clone(),
                strategy: RelinkMatchStrategy::PartialHashAndSize,
                status,
                confidence_score: score,
                reason: String::from("文件大小与首尾哈希一致"),
            };
        }

        if self.policy.allow_filename_duration
            && filename_match
            && duration_diff <= self.policy.duration_tolerance_ms
        {
            let score = compute_deterministic_score(
                RelinkMatchStrategy::FilenameAndDuration,
                sample_rate_match,
                channel_match,
                true,
                duration_diff,
                self.policy.duration_tolerance_ms,
            );
            let status = if score >= self.policy.min_confidence_score {
                RelinkCandidateStatus::ProbableMatch
            } else {
                RelinkCandidateStatus::RejectedMismatch
            };
            return MatchEvaluation {
                candidate_path: candidate.candidate_path.clone(),
                strategy: RelinkMatchStrategy::FilenameAndDuration,
                status,
                confidence_score: score,
                reason: format!("文件名一致且时长误差 {} 毫秒在容差内", duration_diff),
            };
        }

        if self.policy.allow_filename_only && filename_match {
            let score = compute_deterministic_score(
                RelinkMatchStrategy::FilenameOnlyFallback,
                sample_rate_match,
                channel_match,
                true,
                duration_diff,
                self.policy.duration_tolerance_ms,
            );
            let status = if score >= self.policy.min_confidence_score {
                RelinkCandidateStatus::ProbableMatch
            } else {
                RelinkCandidateStatus::RejectedMismatch
            };
            return MatchEvaluation {
                candidate_path: candidate.candidate_path.clone(),
                strategy: RelinkMatchStrategy::FilenameOnlyFallback,
                status,
                confidence_score: score,
                reason: String::from("仅文件名一致，建议人工复核"),
            };
        }

        MatchEvaluation {
            candidate_path: candidate.candidate_path.clone(),
            strategy: RelinkMatchStrategy::FilenameOnlyFallback,
            status: RelinkCandidateStatus::RejectedMismatch,
            confidence_score: 0,
            reason: String::from("未满足任何启用的指纹或元数据匹配策略"),
        }
    }

    pub fn build_plan(
        &mut self,
    ) -> Result<(Vec<AssetRelinkDecision>, RelinkPlanSummary), RelinkError> {
        if self.search_roots.is_empty() {
            return Err(RelinkError::EmptySearchRoots);
        }

        let mut decisions = Vec::with_capacity(self.missing_entries.len());
        let mut summary = RelinkPlanSummary::default();

        for (asset_id, entry) in &self.missing_entries {
            if !entry.is_missing {
                continue;
            }
            summary.total_missing += 1;

            if let Some(existing) = self.resolved_decisions.get(asset_id) {
                accumulate_summary(&mut summary, existing, entry.reference_count);
                decisions.push(existing.clone());
                continue;
            }

            let mut evaluated: Vec<MatchEvaluation> = self
                .candidates
                .iter()
                .map(|cand| self.evaluate_candidate(entry, cand))
                .filter(|eval| eval.status != RelinkCandidateStatus::RejectedMismatch)
                .collect();

            evaluated.sort_by(|a, b| {
                b.confidence_score
                    .cmp(&a.confidence_score)
                    .then_with(|| a.strategy.cmp(&b.strategy))
                    .then_with(|| a.candidate_path.cmp(&b.candidate_path))
            });
            evaluated.truncate(self.policy.max_candidates_per_asset);

            let decision = self.decide_for_entry(entry, evaluated);
            accumulate_summary(&mut summary, &decision, entry.reference_count);
            decisions.push(decision);
        }

        Ok((decisions, summary))
    }

    pub fn apply_manual_override(
        &mut self,
        asset_id: &str,
        candidate_path: &str,
    ) -> Result<AssetRelinkDecision, RelinkError> {
        let entry = self
            .missing_entries
            .get(asset_id)
            .ok_or_else(|| RelinkError::AssetNotFound(asset_id.to_string()))?;
        if self.resolved_decisions.contains_key(asset_id) {
            return Err(RelinkError::AssetAlreadyResolved(asset_id.to_string()));
        }

        let normalized = normalize_media_path(candidate_path, false)?;
        let candidate = self
            .candidates
            .iter()
            .find(|c| c.candidate_path == normalized)
            .ok_or_else(|| RelinkError::CandidateNotFound(normalized.clone()))?;

        let eval = self.evaluate_candidate(entry, candidate);
        let decision = AssetRelinkDecision {
            asset_id: asset_id.to_string(),
            status: RelinkOperationStatus::Linked,
            selected_path: Some(normalized),
            selected_strategy: Some(eval.strategy),
            confidence_score: Some(eval.confidence_score),
            candidates: vec![eval],
            message: String::from("已按人工指定路径完成重链接"),
        };
        self.resolved_decisions
            .insert(asset_id.to_string(), decision.clone());
        Ok(decision)
    }

    pub fn skip_asset(
        &mut self,
        asset_id: &str,
        reason: &str,
    ) -> Result<AssetRelinkDecision, RelinkError> {
        if !self.missing_entries.contains_key(asset_id) {
            return Err(RelinkError::AssetNotFound(asset_id.to_string()));
        }
        if self.resolved_decisions.contains_key(asset_id) {
            return Err(RelinkError::AssetAlreadyResolved(asset_id.to_string()));
        }
        let message = if reason.trim().is_empty() {
            String::from("用户选择跳过该缺失素材")
        } else {
            reason.trim().to_string()
        };
        let decision = AssetRelinkDecision {
            asset_id: asset_id.to_string(),
            status: RelinkOperationStatus::Skipped,
            selected_path: None,
            selected_strategy: None,
            confidence_score: None,
            candidates: Vec::new(),
            message,
        };
        self.resolved_decisions
            .insert(asset_id.to_string(), decision.clone());
        Ok(decision)
    }

    fn decide_for_entry(
        &self,
        entry: &MissingMediaEntry,
        mut candidates: Vec<MatchEvaluation>,
    ) -> AssetRelinkDecision {
        if candidates.is_empty() {
            return AssetRelinkDecision {
                asset_id: entry.asset_id.clone(),
                status: RelinkOperationStatus::Failed,
                selected_path: None,
                selected_strategy: None,
                confidence_score: None,
                candidates,
                message: String::from("未找到符合策略的候选素材文件"),
            };
        }

        let top_score = candidates[0].confidence_score;
        let tied_count = candidates
            .iter()
            .take_while(|c| c.confidence_score == top_score)
            .count();

        if tied_count > 1 && self.policy.reject_ambiguous_auto_link {
            for item in candidates.iter_mut().take(tied_count) {
                item.status = RelinkCandidateStatus::AmbiguousMatch;
            }
            return AssetRelinkDecision {
                asset_id: entry.asset_id.clone(),
                status: RelinkOperationStatus::Conflict,
                selected_path: None,
                selected_strategy: None,
                confidence_score: Some(top_score),
                candidates,
                message: format!("发现 {} 个同等置信度候选文件，需人工确认", tied_count),
            };
        }

        let best = &candidates[0];
        if best.status == RelinkCandidateStatus::ExactMatch {
            return AssetRelinkDecision {
                asset_id: entry.asset_id.clone(),
                status: RelinkOperationStatus::Linked,
                selected_path: Some(best.candidate_path.clone()),
                selected_strategy: Some(best.strategy),
                confidence_score: Some(best.confidence_score),
                candidates,
                message: String::from("已通过完整指纹精确重链接"),
            };
        }

        if self.policy.auto_link_unique_probable {
            return AssetRelinkDecision {
                asset_id: entry.asset_id.clone(),
                status: RelinkOperationStatus::Linked,
                selected_path: Some(best.candidate_path.clone()),
                selected_strategy: Some(best.strategy),
                confidence_score: Some(best.confidence_score),
                candidates,
                message: String::from("已通过唯一高置信度候选自动重链接"),
            };
        }

        AssetRelinkDecision {
            asset_id: entry.asset_id.clone(),
            status: RelinkOperationStatus::Pending,
            selected_path: Some(best.candidate_path.clone()),
            selected_strategy: Some(best.strategy),
            confidence_score: Some(best.confidence_score),
            candidates,
            message: String::from("命中近似候选，等待人工确认"),
        }
    }
}

fn accumulate_summary(
    summary: &mut RelinkPlanSummary,
    decision: &AssetRelinkDecision,
    reference_count: usize,
) {
    match decision.status {
        RelinkOperationStatus::Linked => {
            summary.linked_count += 1;
            summary.total_references_recovered += reference_count;
            match decision.selected_strategy {
                Some(RelinkMatchStrategy::ExactFingerprint) => summary.exact_match_count += 1,
                Some(_) => summary.probable_match_count += 1,
                None => {}
            }
        }
        RelinkOperationStatus::Conflict => {
            summary.conflict_count += 1;
            summary.total_references_unresolved += reference_count;
        }
        RelinkOperationStatus::Skipped => {
            summary.skipped_count += 1;
            summary.total_references_unresolved += reference_count;
        }
        RelinkOperationStatus::Failed => {
            summary.failed_count += 1;
            summary.total_references_unresolved += reference_count;
        }
        RelinkOperationStatus::Pending => {
            summary.total_references_unresolved += reference_count;
        }
    }
}

pub fn normalize_media_path(raw: &str, is_original: bool) -> Result<String, RelinkError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return if is_original {
            Err(RelinkError::EmptyOriginalPath)
        } else {
            Err(RelinkError::EmptyCandidatePath)
        };
    }
    let replaced = trimmed.replace('\\', "/");
    for segment in replaced.split('/') {
        if segment == ".." {
            return Err(RelinkError::PathTraversalRejected(trimmed.to_string()));
        }
    }
    Ok(replaced)
}

pub fn extract_filename_lower(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase()
}

fn validate_hex_digest(label: &str, value: &str, expected_len: usize) -> Result<(), RelinkError> {
    if value.len() != expected_len {
        return Err(RelinkError::InvalidFingerprint(format!(
            "{} 长度应为 {} 位十六进制字符",
            label, expected_len
        )));
    }
    if !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(RelinkError::InvalidFingerprint(format!(
            "{} 只能包含十六进制字符",
            label
        )));
    }
    Ok(())
}

pub fn compute_deterministic_score(
    strategy: RelinkMatchStrategy,
    sample_rate_match: bool,
    channel_match: bool,
    exact_filename: bool,
    duration_diff_ms: u64,
    tolerance_ms: u64,
) -> u32 {
    let base = match strategy {
        RelinkMatchStrategy::ExactFingerprint => 100,
        RelinkMatchStrategy::PartialHashAndSize => 86,
        RelinkMatchStrategy::FilenameAndDuration => 72,
        RelinkMatchStrategy::FilenameOnlyFallback => 50,
    };
    if strategy == RelinkMatchStrategy::ExactFingerprint {
        return base;
    }
    let mut score = base;
    if sample_rate_match {
        score += 4;
    }
    if channel_match {
        score += 3;
    }
    if exact_filename {
        score += 3;
    }
    if duration_diff_ms == 0 {
        score += 2;
    } else if tolerance_ms > 0 && duration_diff_ms <= tolerance_ms {
        score += 1;
    }
    score.min(99)
}

pub fn is_within_search_roots(path: &str, roots: &BTreeSet<String>) -> bool {
    roots.iter().any(|root| {
        if path == root {
            return true;
        }
        if let Some(rest) = path.strip_prefix(root.as_str()) {
            return rest.starts_with('/');
        }
        false
    })
}

#[cfg(test)]
mod tests;
