use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaKind {
    Audio,
    Midi,
    Video,
    ImpulseResponse,
    SamplerPatch,
    AutomationEnvelope,
}

impl MediaKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Midi => "MIDI",
            Self::Video => "视频",
            Self::ImpulseResponse => "脉冲响应",
            Self::SamplerPatch => "采样音色",
            Self::AutomationEnvelope => "自动化包络",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchTier {
    ExactDigest,
    FuzzyContent,
    PathRemapped,
    MetadataExact,
    StemHeuristic,
}

impl MatchTier {
    pub fn priority_rank(&self) -> u8 {
        match self {
            Self::ExactDigest => 5,
            Self::FuzzyContent => 4,
            Self::PathRemapped => 3,
            Self::MetadataExact => 2,
            Self::StemHeuristic => 1,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ExactDigest => "精确摘要匹配",
            Self::FuzzyContent => "模糊哈希匹配",
            Self::PathRemapped => "路径重映射匹配",
            Self::MetadataExact => "元数据一致匹配",
            Self::StemHeuristic => "文件名启发式匹配",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelinkStatus {
    Matched,
    Ambiguous,
    Missing,
    Rejected,
}

impl RelinkStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Matched => "已重连",
            Self::Ambiguous => "存在歧义",
            Self::Missing => "未找到",
            Self::Rejected => "已拒绝",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RelinkError {
    EmptyMediaId,
    EmptyCandidateId,
    EmptyRuleId,
    EmptyPath { field: &'static str },
    InvalidHashLength { actual: usize },
    InvalidHashChar { ch: char },
    InvalidSampleRate { value: u32 },
    InvalidChannels { value: u16 },
    InvalidDuration { value: u64 },
    InvalidThreshold { name: &'static str, value: f64 },
    DuplicateRuleId { rule_id: String },
    DuplicateMediaId { media_id: String },
    DuplicateCandidateId { candidate_id: String },
    MediaNotFound { media_id: String },
    CandidateNotFound { candidate_id: String },
    InvalidPrefixMapping { rule_id: String },
    AmbiguousMatch { media_id: String, count: usize },
    InvalidWindowSize { window: usize },
}

impl fmt::Display for RelinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMediaId => write!(f, "媒体标识不能为空"),
            Self::EmptyCandidateId => write!(f, "候选文件标识不能为空"),
            Self::EmptyRuleId => write!(f, "路径重映射规则标识不能为空"),
            Self::EmptyPath { field } => write!(f, "路径字段不能为空：{field}"),
            Self::InvalidHashLength { actual } => {
                write!(f, "摘要十六进制长度非法，期望 64 位，实际 {actual} 位")
            }
            Self::InvalidHashChar { ch } => write!(f, "摘要包含非十六进制字符：{ch}"),
            Self::InvalidSampleRate { value } => write!(f, "采样率非法：{value}"),
            Self::InvalidChannels { value } => write!(f, "声道数非法：{value}"),
            Self::InvalidDuration { value } => write!(f, "时长参数非法：{value}"),
            Self::InvalidThreshold { name, value } => {
                write!(f, "阈值参数 {name} 超出合法范围：{value}")
            }
            Self::DuplicateRuleId { rule_id } => write!(f, "重复的路径重映射规则标识：{rule_id}"),
            Self::DuplicateMediaId { media_id } => write!(f, "重复的媒体标识：{media_id}"),
            Self::DuplicateCandidateId { candidate_id } => {
                write!(f, "重复的候选文件标识：{candidate_id}")
            }
            Self::MediaNotFound { media_id } => write!(f, "未找到指定媒体引用：{media_id}"),
            Self::CandidateNotFound { candidate_id } => {
                write!(f, "未找到指定候选文件：{candidate_id}")
            }
            Self::InvalidPrefixMapping { rule_id } => {
                write!(f, "路径重映射规则前缀配置无效：{rule_id}")
            }
            Self::AmbiguousMatch { media_id, count } => {
                write!(f, "媒体 {media_id} 存在 {count} 个高置信歧义候选")
            }
            Self::InvalidWindowSize { window } => write!(f, "分片窗口大小必须大于零：{window}"),
        }
    }
}

impl Error for RelinkError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedPath {
    canonical: String,
    file_name: String,
    stem: String,
    extension: String,
    segments: Vec<String>,
}

impl NormalizedPath {
    pub fn parse(raw: &str, field: &'static str) -> Result<Self, RelinkError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(RelinkError::EmptyPath { field });
        }

        let unified = trimmed.replace('\\', "/");
        let is_unc = unified.as_bytes().starts_with(&[b'/', b'/']);
        let is_abs_unix = !is_unc && unified.starts_with('/');

        let mut parts: Vec<String> = Vec::new();
        for seg in unified.split('/') {
            if seg.is_empty() || seg == "." {
                continue;
            }
            if seg == ".." {
                if let Some(last) = parts.last()
                    && last != ".."
                    && !is_windows_drive(last)
                {
                    parts.pop();
                    continue;
                }
                if !is_abs_unix {
                    parts.push("..".to_string());
                }
                continue;
            }
            if is_windows_drive(seg) {
                parts.push(seg.to_ascii_uppercase());
            } else {
                parts.push(seg.to_string());
            }
        }

        let canonical = if is_unc {
            let slash = '/';
            format!("{slash}{slash}{}", parts.join("/"))
        } else if is_abs_unix {
            format!("/{}", parts.join("/"))
        } else {
            parts.join("/")
        };

        if canonical.is_empty() {
            return Err(RelinkError::EmptyPath { field });
        }

        let file_name = parts.last().cloned().unwrap_or_default();
        let (stem, extension) = split_stem_ext(&file_name);

        Ok(Self {
            canonical,
            file_name,
            stem,
            extension,
            segments: parts,
        })
    }

    pub fn canonical(&self) -> &str {
        &self.canonical
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn stem(&self) -> &str {
        &self.stem
    }

    pub fn extension(&self) -> &str {
        &self.extension
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    pub fn trailing_folder_overlap(&self, other: &Self) -> usize {
        let a_len = self.segments.len().saturating_sub(1);
        let b_len = other.segments.len().saturating_sub(1);
        let max_check = a_len.min(b_len);
        let mut matched = 0usize;
        for offset in 1..=max_check {
            let left = &self.segments[a_len - offset];
            let right = &other.segments[b_len - offset];
            if left.eq_ignore_ascii_case(right) {
                matched += 1;
            } else {
                break;
            }
        }
        matched
    }
}

fn is_windows_drive(seg: &str) -> bool {
    let bytes = seg.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn split_stem_ext(file_name: &str) -> (String, String) {
    if let Some(idx) = file_name.rfind('.')
        && idx > 0
        && idx + 1 < file_name.len()
    {
        return (
            file_name[..idx].to_string(),
            file_name[idx + 1..].to_ascii_lowercase(),
        );
    }
    (file_name.to_string(), String::new())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRemapRule {
    pub id: String,
    pub source_prefix: String,
    pub target_prefix: String,
    pub priority: i32,
    pub enabled: bool,
    pub case_insensitive: bool,
}

impl PathRemapRule {
    pub fn new(
        id: impl Into<String>,
        source_prefix: impl Into<String>,
        target_prefix: impl Into<String>,
        priority: i32,
        case_insensitive: bool,
    ) -> Result<Self, RelinkError> {
        let id = id.into().trim().to_string();
        if id.is_empty() {
            return Err(RelinkError::EmptyRuleId);
        }
        let src = NormalizedPath::parse(&source_prefix.into(), "source_prefix")?;
        let dst = NormalizedPath::parse(&target_prefix.into(), "target_prefix")?;
        if src.canonical().is_empty() || dst.canonical().is_empty() {
            return Err(RelinkError::InvalidPrefixMapping { rule_id: id });
        }
        Ok(Self {
            id,
            source_prefix: src.canonical().to_string(),
            target_prefix: dst.canonical().to_string(),
            priority,
            enabled: true,
            case_insensitive,
        })
    }

    pub fn try_remap(&self, path: &NormalizedPath) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let input = path.canonical();
        let src = self.source_prefix.as_str();
        let matched = if self.case_insensitive {
            starts_with_ascii_ci(input, src)
        } else {
            input.starts_with(src)
        };
        if !matched {
            return None;
        }
        let remainder = &input[src.len()..];
        if !remainder.is_empty() && !remainder.starts_with('/') && !src.ends_with('/') {
            return None;
        }
        let trimmed_dst = self.target_prefix.trim_end_matches('/');
        let trimmed_rem = remainder.trim_start_matches('/');
        if trimmed_rem.is_empty() {
            Some(trimmed_dst.to_string())
        } else {
            Some(format!("{trimmed_dst}/{trimmed_rem}"))
        }
    }
}

fn starts_with_ascii_ci(text: &str, prefix: &str) -> bool {
    if text.len() < prefix.len() {
        return false;
    }
    text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyFingerprint {
    pub exact_digest_hex: String,
    pub simhash64: u64,
    pub shingles: BTreeSet<u64>,
    pub byte_size: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: u64,
}

impl FuzzyFingerprint {
    pub fn new(
        exact_digest_hex: impl Into<String>,
        simhash64: u64,
        shingles: BTreeSet<u64>,
        byte_size: u64,
        sample_rate_hz: u32,
        channels: u16,
        duration_ms: u64,
    ) -> Result<Self, RelinkError> {
        let digest = exact_digest_hex.into().trim().to_ascii_lowercase();
        validate_hex_digest(&digest)?;
        if sample_rate_hz == 0 {
            return Err(RelinkError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        if channels == 0 {
            return Err(RelinkError::InvalidChannels { value: channels });
        }
        if duration_ms == 0 {
            return Err(RelinkError::InvalidDuration { value: duration_ms });
        }
        Ok(Self {
            exact_digest_hex: digest,
            simhash64,
            shingles,
            byte_size,
            sample_rate_hz,
            channels,
            duration_ms,
        })
    }

    pub fn from_bytes(
        bytes: &[u8],
        sample_rate_hz: u32,
        channels: u16,
        duration_ms: u64,
        window: usize,
        max_shingles: usize,
    ) -> Result<Self, RelinkError> {
        let digest = compute_hex_digest(bytes);
        let shingles = compute_shingles(bytes, window, max_shingles)?;
        let features: Vec<(u64, i32)> = shingles.iter().copied().map(|h| (h, 1)).collect();
        let simhash64 = compute_simhash64(&features);
        Self::new(
            digest,
            simhash64,
            shingles,
            bytes.len() as u64,
            sample_rate_hz,
            channels,
            duration_ms,
        )
    }

    pub fn metadata_matches(&self, other: &Self, max_size_drift_ratio: f64) -> bool {
        if self.sample_rate_hz != other.sample_rate_hz
            || self.channels != other.channels
            || self.duration_ms != other.duration_ms
        {
            return false;
        }
        let max_size = self.byte_size.max(other.byte_size);
        if max_size == 0 {
            return true;
        }
        let diff = self.byte_size.abs_diff(other.byte_size);
        (diff as f64 / max_size as f64) <= max_size_drift_ratio
    }
}

fn validate_hex_digest(digest: &str) -> Result<(), RelinkError> {
    if digest.len() != 64 {
        return Err(RelinkError::InvalidHashLength {
            actual: digest.len(),
        });
    }
    for ch in digest.chars() {
        if !ch.is_ascii_hexdigit() {
            return Err(RelinkError::InvalidHashChar { ch });
        }
    }
    Ok(())
}

pub fn fnv1a_64(data: &[u8], seed: u64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ seed;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3_u64);
    }
    hash
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15_u64);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9_u64);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb_u64);
    z ^ (z >> 31)
}

pub fn compute_hex_digest(data: &[u8]) -> String {
    let l0 = splitmix64(fnv1a_64(data, 0x1111_1111_1111_1111));
    let l1 = splitmix64(fnv1a_64(data, 0x2222_2222_2222_2222));
    let l2 = splitmix64(fnv1a_64(data, 0x3333_3333_3333_3333));
    let l3 = splitmix64(fnv1a_64(data, 0x4444_4444_4444_4444));
    format!("{l0:016x}{l1:016x}{l2:016x}{l3:016x}")
}

pub fn compute_shingles(
    data: &[u8],
    window: usize,
    max_shingles: usize,
) -> Result<BTreeSet<u64>, RelinkError> {
    if window == 0 {
        return Err(RelinkError::InvalidWindowSize { window });
    }
    let mut out = BTreeSet::new();
    if max_shingles == 0 || data.is_empty() {
        return Ok(out);
    }
    if data.len() <= window {
        out.insert(fnv1a_64(data, 0));
        return Ok(out);
    }
    for slice in data.windows(window) {
        let h = fnv1a_64(slice, 0);
        out.insert(h);
        if out.len() > max_shingles
            && let Some(last) = out.iter().next_back().copied()
        {
            out.remove(&last);
        }
    }
    Ok(out)
}

pub fn compute_simhash64(features: &[(u64, i32)]) -> u64 {
    let mut acc = [0_i64; 64];
    for (hash, weight) in features {
        let w = i64::from(*weight);
        for (bit, slot) in acc.iter_mut().enumerate() {
            if ((hash >> bit) & 1) == 1 {
                *slot += w;
            } else {
                *slot -= w;
            }
        }
    }
    let mut out = 0_u64;
    for (bit, slot) in acc.iter().enumerate() {
        if *slot >= 0 {
            out |= 1_u64 << bit;
        }
    }
    out
}

pub fn hamming_distance_u64(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

pub fn jaccard_similarity(a: &BTreeSet<u64>, b: &BTreeSet<u64>) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let inter = a.intersection(b).count();
    let union = a.union(b).count();
    if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    }
}

pub fn normalized_levenshtein(a: &str, b: &str) -> f64 {
    let left: Vec<char> = a.to_lowercase().chars().collect();
    let right: Vec<char> = b.to_lowercase().chars().collect();
    if left.is_empty() && right.is_empty() {
        return 1.0;
    }
    let max_len = left.len().max(right.len());
    let mut prev: Vec<usize> = (0..=right.len()).collect();
    let mut curr = vec![0usize; right.len() + 1];

    for (i, lc) in left.iter().enumerate() {
        curr[0] = i + 1;
        for (j, rc) in right.iter().enumerate() {
            let cost = usize::from(lc != rc);
            let del = prev[j + 1] + 1;
            let ins = curr[j] + 1;
            let sub = prev[j] + cost;
            curr[j + 1] = del.min(ins).min(sub);
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    1.0 - (prev[right.len()] as f64 / max_len as f64)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaRef {
    pub id: String,
    pub original_path: NormalizedPath,
    pub kind: MediaKind,
    pub fingerprint: FuzzyFingerprint,
}

impl MediaRef {
    pub fn new(
        id: impl Into<String>,
        original_path: &str,
        kind: MediaKind,
        fingerprint: FuzzyFingerprint,
    ) -> Result<Self, RelinkError> {
        let id = id.into().trim().to_string();
        if id.is_empty() {
            return Err(RelinkError::EmptyMediaId);
        }
        let path = NormalizedPath::parse(original_path, "original_path")?;
        Ok(Self {
            id,
            original_path: path,
            kind,
            fingerprint,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskCandidate {
    pub id: String,
    pub path: NormalizedPath,
    pub kind: MediaKind,
    pub fingerprint: FuzzyFingerprint,
}

impl DiskCandidate {
    pub fn new(
        id: impl Into<String>,
        path: &str,
        kind: MediaKind,
        fingerprint: FuzzyFingerprint,
    ) -> Result<Self, RelinkError> {
        let id = id.into().trim().to_string();
        if id.is_empty() {
            return Err(RelinkError::EmptyCandidateId);
        }
        let parsed = NormalizedPath::parse(path, "candidate_path")?;
        Ok(Self {
            id,
            path: parsed,
            kind,
            fingerprint,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchPolicy {
    pub max_hamming_distance: u32,
    pub min_jaccard_ratio: f64,
    pub min_total_score: f64,
    pub auto_link_margin: f64,
    pub max_size_drift_ratio: f64,
    pub require_same_kind: bool,
    pub require_same_extension: bool,
    pub max_candidates_kept: usize,
}

impl MatchPolicy {
    pub fn default_strict() -> Self {
        Self {
            max_hamming_distance: 12,
            min_jaccard_ratio: 0.45,
            min_total_score: 0.55,
            auto_link_margin: 0.08,
            max_size_drift_ratio: 0.05,
            require_same_kind: true,
            require_same_extension: false,
            max_candidates_kept: 5,
        }
    }

    pub fn validate(&self) -> Result<(), RelinkError> {
        check_unit_range("min_jaccard_ratio", self.min_jaccard_ratio)?;
        check_unit_range("min_total_score", self.min_total_score)?;
        check_unit_range("auto_link_margin", self.auto_link_margin)?;
        check_unit_range("max_size_drift_ratio", self.max_size_drift_ratio)?;
        if self.max_hamming_distance > 64 {
            return Err(RelinkError::InvalidThreshold {
                name: "max_hamming_distance",
                value: f64::from(self.max_hamming_distance),
            });
        }
        Ok(())
    }
}

fn check_unit_range(name: &'static str, value: f64) -> Result<(), RelinkError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(RelinkError::InvalidThreshold { name, value });
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchCandidateScore {
    pub candidate_id: String,
    pub path: String,
    pub tier: MatchTier,
    pub total_score: f64,
    pub hamming_distance: u32,
    pub jaccard_similarity: f64,
    pub name_similarity: f64,
    pub remapped_match: bool,
    pub metadata_match: bool,
    pub folder_overlap: usize,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RelinkDecision {
    pub media_id: String,
    pub original_path: String,
    pub status: RelinkStatus,
    pub selected_candidate_id: Option<String>,
    pub selected_path: Option<String>,
    pub selected_tier: Option<MatchTier>,
    pub confidence: f64,
    pub candidates: Vec<MatchCandidateScore>,
    pub diagnostic: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelinkSummary {
    pub total_media: usize,
    pub matched: usize,
    pub ambiguous: usize,
    pub missing: usize,
    pub rejected: usize,
    pub exact_hits: usize,
    pub fuzzy_hits: usize,
    pub remapped_hits: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelinkAuditEvent {
    pub sequence: u64,
    pub media_id: String,
    pub action: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RelinkPlan {
    pub decisions: BTreeMap<String, RelinkDecision>,
    pub summary: RelinkSummary,
    pub audit_log: Vec<RelinkAuditEvent>,
}

impl RelinkPlan {
    pub fn recompute_summary(&mut self) {
        let mut s = RelinkSummary {
            total_media: self.decisions.len(),
            matched: 0,
            ambiguous: 0,
            missing: 0,
            rejected: 0,
            exact_hits: 0,
            fuzzy_hits: 0,
            remapped_hits: 0,
        };
        for d in self.decisions.values() {
            match d.status {
                RelinkStatus::Matched => {
                    s.matched += 1;
                    match d.selected_tier {
                        Some(MatchTier::ExactDigest) => s.exact_hits += 1,
                        Some(MatchTier::FuzzyContent) => s.fuzzy_hits += 1,
                        Some(MatchTier::PathRemapped) => s.remapped_hits += 1,
                        _ => {}
                    }
                }
                RelinkStatus::Ambiguous => s.ambiguous += 1,
                RelinkStatus::Missing => s.missing += 1,
                RelinkStatus::Rejected => s.rejected += 1,
            }
        }
        self.summary = s;
    }

    pub fn canonical_manifest_lines(&self) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.decisions.len());
        for d in self.decisions.values() {
            let target = d.selected_path.as_deref().unwrap_or("-");
            let tier = d.selected_tier.map(|t| t.label_zh()).unwrap_or("无");
            lines.push(format!(
                "{}|{}|{}|{}|{:.4}|{}",
                d.media_id,
                d.status.label_zh(),
                tier,
                d.original_path,
                d.confidence,
                target
            ));
        }
        lines
    }
}

pub struct RelinkRegistry {
    policy: MatchPolicy,
    rules: BTreeMap<String, PathRemapRule>,
    media_refs: BTreeMap<String, MediaRef>,
    candidates: BTreeMap<String, DiskCandidate>,
    rejected_pairs: BTreeMap<String, BTreeSet<String>>,
    audit_seq: u64,
}

impl RelinkRegistry {
    pub fn new(policy: MatchPolicy) -> Result<Self, RelinkError> {
        policy.validate()?;
        Ok(Self {
            policy,
            rules: BTreeMap::new(),
            media_refs: BTreeMap::new(),
            candidates: BTreeMap::new(),
            rejected_pairs: BTreeMap::new(),
            audit_seq: 0,
        })
    }

    pub fn add_rule(&mut self, rule: PathRemapRule) -> Result<(), RelinkError> {
        if self.rules.contains_key(&rule.id) {
            return Err(RelinkError::DuplicateRuleId { rule_id: rule.id });
        }
        self.rules.insert(rule.id.clone(), rule);
        Ok(())
    }

    pub fn add_media_ref(&mut self, media: MediaRef) -> Result<(), RelinkError> {
        if self.media_refs.contains_key(&media.id) {
            return Err(RelinkError::DuplicateMediaId { media_id: media.id });
        }
        self.media_refs.insert(media.id.clone(), media);
        Ok(())
    }

    pub fn add_candidate(&mut self, candidate: DiskCandidate) -> Result<(), RelinkError> {
        if self.candidates.contains_key(&candidate.id) {
            return Err(RelinkError::DuplicateCandidateId {
                candidate_id: candidate.id,
            });
        }
        self.candidates.insert(candidate.id.clone(), candidate);
        Ok(())
    }

    pub fn set_rule_enabled(&mut self, rule_id: &str, enabled: bool) -> Result<(), RelinkError> {
        let rule =
            self.rules
                .get_mut(rule_id)
                .ok_or_else(|| RelinkError::InvalidPrefixMapping {
                    rule_id: rule_id.to_string(),
                })?;
        rule.enabled = enabled;
        Ok(())
    }

    pub fn reject_candidate(
        &mut self,
        media_id: &str,
        candidate_id: &str,
    ) -> Result<(), RelinkError> {
        if !self.media_refs.contains_key(media_id) {
            return Err(RelinkError::MediaNotFound {
                media_id: media_id.to_string(),
            });
        }
        if !self.candidates.contains_key(candidate_id) {
            return Err(RelinkError::CandidateNotFound {
                candidate_id: candidate_id.to_string(),
            });
        }
        self.rejected_pairs
            .entry(media_id.to_string())
            .or_default()
            .insert(candidate_id.to_string());
        Ok(())
    }

    pub fn resolve_remapped_paths(&self, path: &NormalizedPath) -> Vec<(String, String)> {
        let mut active: Vec<&PathRemapRule> = self.rules.values().filter(|r| r.enabled).collect();
        active.sort_by(|a, b| {
            b.source_prefix
                .len()
                .cmp(&a.source_prefix.len())
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for rule in active {
            if let Some(mapped) = rule.try_remap(path)
                && seen.insert(mapped.clone())
            {
                out.push((rule.id.clone(), mapped));
            }
        }
        out
    }

    pub fn build_plan(&mut self) -> RelinkPlan {
        let mut decisions = BTreeMap::new();
        let mut audit_log = Vec::new();

        for (media_id, media) in &self.media_refs {
            let decision = self.evaluate_media(media);
            self.audit_seq += 1;
            audit_log.push(RelinkAuditEvent {
                sequence: self.audit_seq,
                media_id: media_id.clone(),
                action: "自动重连评估".to_string(),
                detail: format!(
                    "状态={}，候选数={}，置信度={:.4}",
                    decision.status.label_zh(),
                    decision.candidates.len(),
                    decision.confidence
                ),
            });
            decisions.insert(media_id.clone(), decision);
        }

        let mut plan = RelinkPlan {
            decisions,
            summary: RelinkSummary {
                total_media: 0,
                matched: 0,
                ambiguous: 0,
                missing: 0,
                rejected: 0,
                exact_hits: 0,
                fuzzy_hits: 0,
                remapped_hits: 0,
            },
            audit_log,
        };
        plan.recompute_summary();
        plan
    }

    pub fn apply_manual_override(
        &mut self,
        plan: &mut RelinkPlan,
        media_id: &str,
        candidate_id: &str,
    ) -> Result<(), RelinkError> {
        let candidate =
            self.candidates
                .get(candidate_id)
                .ok_or_else(|| RelinkError::CandidateNotFound {
                    candidate_id: candidate_id.to_string(),
                })?;
        let decision =
            plan.decisions
                .get_mut(media_id)
                .ok_or_else(|| RelinkError::MediaNotFound {
                    media_id: media_id.to_string(),
                })?;

        decision.status = RelinkStatus::Matched;
        decision.selected_candidate_id = Some(candidate.id.clone());
        decision.selected_path = Some(candidate.path.canonical().to_string());
        decision.selected_tier = Some(MatchTier::PathRemapped);
        decision.confidence = 1.0;
        decision.diagnostic = format!("已人工指定重连至候选 {}", candidate.id);

        self.audit_seq += 1;
        plan.audit_log.push(RelinkAuditEvent {
            sequence: self.audit_seq,
            media_id: media_id.to_string(),
            action: "人工覆盖重连".to_string(),
            detail: format!("目标={}", candidate.path.canonical()),
        });
        plan.recompute_summary();
        Ok(())
    }

    fn evaluate_media(&self, media: &MediaRef) -> RelinkDecision {
        let rejected = self.rejected_pairs.get(&media.id);
        let remapped = self.resolve_remapped_paths(&media.original_path);
        let remapped_paths: BTreeSet<String> = remapped
            .iter()
            .map(|(_, p)| p.to_ascii_lowercase())
            .collect();

        let mut scored = Vec::new();
        let mut had_rejected = false;

        for candidate in self.candidates.values() {
            if let Some(rej_set) = rejected
                && rej_set.contains(&candidate.id)
            {
                had_rejected = true;
                continue;
            }
            if self.policy.require_same_kind && candidate.kind != media.kind {
                continue;
            }
            if self.policy.require_same_extension
                && !media
                    .original_path
                    .extension()
                    .eq_ignore_ascii_case(candidate.path.extension())
            {
                continue;
            }
            if let Some(score) = self.score_candidate(media, candidate, &remapped_paths) {
                scored.push(score);
            }
        }

        scored.sort_by(|a, b| {
            b.tier
                .priority_rank()
                .cmp(&a.tier.priority_rank())
                .then_with(|| b.total_score.total_cmp(&a.total_score))
                .then_with(|| a.hamming_distance.cmp(&b.hamming_distance))
                .then_with(|| b.folder_overlap.cmp(&a.folder_overlap))
                .then_with(|| a.candidate_id.cmp(&b.candidate_id))
        });
        if self.policy.max_candidates_kept > 0 && scored.len() > self.policy.max_candidates_kept {
            scored.truncate(self.policy.max_candidates_kept);
        }

        if scored.is_empty() {
            let status = if had_rejected {
                RelinkStatus::Rejected
            } else {
                RelinkStatus::Missing
            };
            let diagnostic = if had_rejected {
                "所有候选均已被人工拒绝".to_string()
            } else {
                "未发现满足阈值的候选文件".to_string()
            };
            return RelinkDecision {
                media_id: media.id.clone(),
                original_path: media.original_path.canonical().to_string(),
                status,
                selected_candidate_id: None,
                selected_path: None,
                selected_tier: None,
                confidence: 0.0,
                candidates: scored,
                diagnostic,
            };
        }

        let top = &scored[0];
        let is_ambiguous = if scored.len() >= 2 {
            let second = &scored[1];
            top.tier == second.tier
                && (top.total_score - second.total_score) < self.policy.auto_link_margin
        } else {
            false
        };

        if is_ambiguous {
            return RelinkDecision {
                media_id: media.id.clone(),
                original_path: media.original_path.canonical().to_string(),
                status: RelinkStatus::Ambiguous,
                selected_candidate_id: None,
                selected_path: None,
                selected_tier: Some(top.tier),
                confidence: top.total_score,
                candidates: scored,
                diagnostic: "存在多个分值接近的候选，需人工确认".to_string(),
            };
        }

        let selected_candidate_id = top.candidate_id.clone();
        let selected_path = top.path.clone();
        let selected_tier = top.tier;
        let confidence = top.total_score;
        let diagnostic = format!("通过{}自动重连", selected_tier.label_zh());
        RelinkDecision {
            media_id: media.id.clone(),
            original_path: media.original_path.canonical().to_string(),
            status: RelinkStatus::Matched,
            selected_candidate_id: Some(selected_candidate_id),
            selected_path: Some(selected_path),
            selected_tier: Some(selected_tier),
            confidence,
            candidates: scored,
            diagnostic,
        }
    }

    fn score_candidate(
        &self,
        media: &MediaRef,
        candidate: &DiskCandidate,
        remapped_paths: &BTreeSet<String>,
    ) -> Option<MatchCandidateScore> {
        let exact_match =
            media.fingerprint.exact_digest_hex == candidate.fingerprint.exact_digest_hex;
        let hamming =
            hamming_distance_u64(media.fingerprint.simhash64, candidate.fingerprint.simhash64);
        let jaccard =
            jaccard_similarity(&media.fingerprint.shingles, &candidate.fingerprint.shingles);
        let name_sim = normalized_levenshtein(media.original_path.stem(), candidate.path.stem());
        let remapped_match =
            remapped_paths.contains(&candidate.path.canonical().to_ascii_lowercase());
        let metadata_match = media
            .fingerprint
            .metadata_matches(&candidate.fingerprint, self.policy.max_size_drift_ratio);
        let folder_overlap = media.original_path.trailing_folder_overlap(&candidate.path);
        let folder_bonus = (folder_overlap.min(4) as f64) * 0.04;

        let mut reasons = Vec::new();
        let (tier, total_score) = if exact_match {
            reasons.push("精确摘要完全一致".to_string());
            if remapped_match {
                reasons.push("命中路径重映射规则".to_string());
            }
            (
                MatchTier::ExactDigest,
                (0.98 + (folder_bonus * 0.5)).min(1.0),
            )
        } else if hamming <= self.policy.max_hamming_distance
            && jaccard >= self.policy.min_jaccard_ratio
        {
            reasons.push(format!("SimHash 汉明距离={hamming}"));
            reasons.push(format!("分片 Jaccard={jaccard:.3}"));
            let sim_part = 1.0 - (hamming as f64 / 64.0);
            let score =
                (0.45 * sim_part + 0.35 * jaccard + 0.12 * name_sim + folder_bonus).min(0.97);
            (MatchTier::FuzzyContent, score)
        } else if remapped_match {
            reasons.push("命中路径重映射规则".to_string());
            let meta_part = if metadata_match { 0.25 } else { 0.05 };
            let score = (0.60 + meta_part + 0.10 * name_sim).min(0.95);
            (MatchTier::PathRemapped, score)
        } else if metadata_match && name_sim >= 0.65 {
            reasons.push("音频元数据与时长在容差内一致".to_string());
            reasons.push(format!("主文件名相似度={name_sim:.3}"));
            let score = (0.50 + 0.35 * name_sim + folder_bonus).min(0.89);
            (MatchTier::MetadataExact, score)
        } else if name_sim >= 0.85 {
            reasons.push(format!("主文件名高度相似={name_sim:.3}"));
            let score = (0.52 * name_sim + folder_bonus + 0.10).min(0.75);
            (MatchTier::StemHeuristic, score)
        } else {
            return None;
        };

        if total_score < self.policy.min_total_score {
            return None;
        }

        Some(MatchCandidateScore {
            candidate_id: candidate.id.clone(),
            path: candidate.path.canonical().to_string(),
            tier,
            total_score,
            hamming_distance: hamming,
            jaccard_similarity: jaccard,
            name_similarity: name_sim,
            remapped_match,
            metadata_match,
            folder_overlap,
            reasons,
        })
    }
}

#[cfg(test)]
mod tests;
