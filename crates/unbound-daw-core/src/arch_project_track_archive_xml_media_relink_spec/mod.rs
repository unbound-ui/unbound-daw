use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinkSpecError {
    EmptyArchiveId,
    EmptyMediaId,
    DuplicateMediaId(String),
    EmptyMediaPath(String),
    InvalidSampleRate {
        media_id: String,
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        media_id: String,
        channel_count: u16,
    },
    InvalidFrameLength {
        media_id: String,
        frame_length: u64,
    },
    InvalidDigestHex {
        media_id: String,
        algorithm: HashAlgorithm,
        reason: String,
    },
    EmptyCandidateId,
    DuplicateCandidateId(String),
    InvalidPolicyThreshold(String),
    InvalidPathSegment(String),
}

impl fmt::Display for RelinkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyArchiveId => write!(f, "音轨归档清单标识不能为空"),
            Self::EmptyMediaId => write!(f, "媒体依赖条目标识不能为空"),
            Self::DuplicateMediaId(id) => write!(f, "归档清单中存在重复的媒体标识：{id}"),
            Self::EmptyMediaPath(id) => write!(f, "媒体条目路径不能为空：{id}"),
            Self::InvalidSampleRate {
                media_id,
                sample_rate_hz,
            } => write!(f, "媒体条目 {media_id} 的采样率无效：{sample_rate_hz} 赫兹"),
            Self::InvalidChannelCount {
                media_id,
                channel_count,
            } => write!(f, "媒体条目 {media_id} 的声道数无效：{channel_count}"),
            Self::InvalidFrameLength {
                media_id,
                frame_length,
            } => write!(f, "媒体条目 {media_id} 的采样帧长无效：{frame_length}"),
            Self::InvalidDigestHex {
                media_id,
                algorithm,
                reason,
            } => write!(
                f,
                "媒体条目 {media_id} 的 {} 摘要无效：{reason}",
                algorithm.label_zh()
            ),
            Self::EmptyCandidateId => write!(f, "候选媒体标识不能为空"),
            Self::DuplicateCandidateId(id) => write!(f, "候选池中存在重复的候选媒体标识：{id}"),
            Self::InvalidPolicyThreshold(reason) => write!(f, "重链策略参数无效：{reason}"),
            Self::InvalidPathSegment(raw) => write!(f, "无法归一化空路径或无效路径：{raw}"),
        }
    }
}

impl Error for RelinkSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HashAlgorithm {
    Sha256,
    Fnv1a64,
}

impl HashAlgorithm {
    pub fn required_hex_len(self) -> usize {
        match self {
            Self::Sha256 => 64,
            Self::Fnv1a64 => 16,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sha256 => "SHA-256",
            Self::Fnv1a64 => "FNV-1a(64位)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MediaDigest {
    pub algorithm: HashAlgorithm,
    pub hex_value: String,
    pub version_tag: String,
}

impl MediaDigest {
    pub fn new(
        media_id: &str,
        algorithm: HashAlgorithm,
        raw_hex: &str,
        version_tag: &str,
    ) -> Result<Self, RelinkSpecError> {
        let trimmed = raw_hex.trim();
        let required_len = algorithm.required_hex_len();
        if trimmed.len() != required_len {
            return Err(RelinkSpecError::InvalidDigestHex {
                media_id: media_id.to_string(),
                algorithm,
                reason: format!(
                    "长度应为 {required_len} 位十六进制字符，实际为 {} 位",
                    trimmed.len()
                ),
            });
        }
        if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(RelinkSpecError::InvalidDigestHex {
                media_id: media_id.to_string(),
                algorithm,
                reason: "包含非十六进制字符".to_string(),
            });
        }
        let normalized_tag = version_tag.trim();
        let final_tag = if normalized_tag.is_empty() {
            "默认版本".to_string()
        } else {
            normalized_tag.to_string()
        };
        Ok(Self {
            algorithm,
            hex_value: trimmed.to_ascii_lowercase(),
            version_tag: final_tag,
        })
    }
}

pub fn compute_fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0100_0000_01b3;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(prime);
    }
    format!("{hash:016x}")
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let k_table: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];

    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(bytes.len() + 72);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let offset = i * 4;
            w[i] = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k_table[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = String::with_capacity(64);
    for word in state {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormatSpec {
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub frame_length: u64,
    pub bit_depth: Option<u16>,
}

impl AudioFormatSpec {
    pub fn validate(&self, media_id: &str) -> Result<(), RelinkSpecError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 1_536_000 {
            return Err(RelinkSpecError::InvalidSampleRate {
                media_id: media_id.to_string(),
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channel_count == 0 || self.channel_count > 128 {
            return Err(RelinkSpecError::InvalidChannelCount {
                media_id: media_id.to_string(),
                channel_count: self.channel_count,
            });
        }
        if self.frame_length == 0 {
            return Err(RelinkSpecError::InvalidFrameLength {
                media_id: media_id.to_string(),
                frame_length: self.frame_length,
            });
        }
        Ok(())
    }

    pub fn duration_millis(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        let numerator = u128::from(self.frame_length).saturating_mul(1000);
        let denom = u128::from(self.sample_rate_hz);
        let rounded = numerator.saturating_add(denom / 2) / denom;
        if rounded > u128::from(u64::MAX) {
            u64::MAX
        } else {
            rounded as u64
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPath {
    pub raw: String,
    pub normalized: String,
    pub was_absolute: bool,
    pub drive_prefix: Option<String>,
    pub escaped_parent_depth: usize,
    pub segments: Vec<String>,
    pub file_name: String,
    pub file_stem: String,
    pub extension: String,
}

pub fn normalize_cross_platform_path(raw: &str) -> Result<NormalizedPath, RelinkSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(RelinkSpecError::InvalidPathSegment(raw.to_string()));
    }

    let unified: String = trimmed
        .chars()
        .map(|ch| if ch == '\\' { '/' } else { ch })
        .collect();

    let mut rest = unified.as_str();
    let mut was_absolute = false;
    let mut drive_prefix = None;

    let bytes = rest.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive_char = (bytes[0] as char).to_ascii_uppercase();
        drive_prefix = Some(format!("{drive_char}:"));
        rest = &rest[2..];
        if rest.starts_with('/') {
            was_absolute = true;
            rest = rest.trim_start_matches('/');
        }
    } else if rest.starts_with('/') {
        was_absolute = true;
        rest = rest.trim_start_matches('/');
    }

    let mut stack: Vec<String> = Vec::new();
    let mut escaped_parent_depth: usize = 0;

    for token in rest.split('/') {
        if token.is_empty() || token == "." {
            continue;
        }
        if token == ".." {
            if stack.pop().is_none() && !was_absolute {
                escaped_parent_depth = escaped_parent_depth.saturating_add(1);
            }
            continue;
        }
        stack.push(token.to_string());
    }

    if stack.is_empty() {
        return Err(RelinkSpecError::InvalidPathSegment(raw.to_string()));
    }

    let mut normalized_parts: Vec<String> = Vec::new();
    for _ in 0..escaped_parent_depth {
        normalized_parts.push("..".to_string());
    }
    normalized_parts.extend(stack.iter().cloned());
    let normalized = normalized_parts.join("/");

    let file_name = match stack.last() {
        Some(name) => name.clone(),
        None => String::new(),
    };
    let (file_stem, extension) = split_file_name(&file_name);

    Ok(NormalizedPath {
        raw: raw.to_string(),
        normalized,
        was_absolute,
        drive_prefix,
        escaped_parent_depth,
        segments: stack,
        file_name,
        file_stem,
        extension,
    })
}

fn split_file_name(file_name: &str) -> (String, String) {
    match file_name.rfind('.') {
        Some(idx) if idx > 0 && idx + 1 < file_name.len() => (
            file_name[..idx].to_string(),
            file_name[idx + 1..].to_ascii_lowercase(),
        ),
        _ => (file_name.to_string(), String::new()),
    }
}

pub fn relative_path_similarity_bps(archived: &NormalizedPath, candidate: &NormalizedPath) -> u16 {
    if archived.segments.is_empty() || candidate.segments.is_empty() {
        return 0;
    }
    let exp_dirs = &archived.segments[..archived.segments.len().saturating_sub(1)];
    let cand_dirs = &candidate.segments[..candidate.segments.len().saturating_sub(1)];
    if exp_dirs.is_empty() && cand_dirs.is_empty() {
        return 10_000;
    }
    if exp_dirs.is_empty() || cand_dirs.is_empty() {
        return 2_500;
    }
    let mut matched = 0usize;
    for (a, b) in exp_dirs.iter().rev().zip(cand_dirs.iter().rev()) {
        if a.eq_ignore_ascii_case(b) {
            matched = matched.saturating_add(1);
        } else {
            break;
        }
    }
    let denom = exp_dirs.len().max(cand_dirs.len());
    ((matched.saturating_mul(10_000)) / denom) as u16
}

fn normalized_token_similarity_bps(a: &str, b: &str) -> u16 {
    let a_lower = a.to_ascii_lowercase();
    let b_lower = b.to_ascii_lowercase();
    if a_lower == b_lower {
        return 10_000;
    }
    let a_chars: Vec<char> = a_lower.chars().collect();
    let b_chars: Vec<char> = b_lower.chars().collect();
    let max_len = a_chars.len().max(b_chars.len());
    if max_len == 0 {
        return 10_000;
    }
    let dist = levenshtein_distance(&a_chars, &b_chars);
    let kept = max_len.saturating_sub(dist);
    ((kept.saturating_mul(10_000)) / max_len) as u16
}

fn levenshtein_distance(a: &[char], b: &[char]) -> usize {
    let m = a.len();
    let n = b.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            let deletion = prev[j].saturating_add(1);
            let insertion = curr[j - 1].saturating_add(1);
            let substitution = prev[j - 1].saturating_add(cost);
            curr[j] = deletion.min(insertion).min(substitution);
        }
        prev.copy_from_slice(&curr);
    }
    prev[n]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveMediaDependency {
    pub media_id: String,
    pub track_id: String,
    pub clip_ids: BTreeSet<String>,
    pub archived_path: NormalizedPath,
    pub format: AudioFormatSpec,
    pub digests: Vec<MediaDigest>,
    pub required: bool,
}

impl ArchiveMediaDependency {
    pub fn new(
        media_id: &str,
        track_id: &str,
        clip_ids: BTreeSet<String>,
        raw_archived_path: &str,
        format: AudioFormatSpec,
        digests: Vec<MediaDigest>,
        required: bool,
    ) -> Result<Self, RelinkSpecError> {
        let trimmed_id = media_id.trim();
        if trimmed_id.is_empty() {
            return Err(RelinkSpecError::EmptyMediaId);
        }
        let trimmed_path = raw_archived_path.trim();
        if trimmed_path.is_empty() {
            return Err(RelinkSpecError::EmptyMediaPath(trimmed_id.to_string()));
        }
        let archived_path = normalize_cross_platform_path(trimmed_path)?;
        format.validate(trimmed_id)?;
        Ok(Self {
            media_id: trimmed_id.to_string(),
            track_id: track_id.trim().to_string(),
            clip_ids,
            archived_path,
            format,
            digests,
            required,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackArchiveMediaIndex {
    pub archive_id: String,
    pub archive_root: NormalizedPath,
    pub entries: BTreeMap<String, ArchiveMediaDependency>,
    pub by_sha256: BTreeMap<String, BTreeSet<String>>,
    pub by_fnv1a64: BTreeMap<String, BTreeSet<String>>,
    pub by_file_name_lower: BTreeMap<String, BTreeSet<String>>,
    pub by_track_id: BTreeMap<String, BTreeSet<String>>,
}

impl TrackArchiveMediaIndex {
    pub fn new(archive_id: &str, raw_archive_root: &str) -> Result<Self, RelinkSpecError> {
        let trimmed_id = archive_id.trim();
        if trimmed_id.is_empty() {
            return Err(RelinkSpecError::EmptyArchiveId);
        }
        let archive_root = normalize_cross_platform_path(raw_archive_root)?;
        Ok(Self {
            archive_id: trimmed_id.to_string(),
            archive_root,
            entries: BTreeMap::new(),
            by_sha256: BTreeMap::new(),
            by_fnv1a64: BTreeMap::new(),
            by_file_name_lower: BTreeMap::new(),
            by_track_id: BTreeMap::new(),
        })
    }

    pub fn insert_dependency(
        &mut self,
        dependency: ArchiveMediaDependency,
    ) -> Result<(), RelinkSpecError> {
        if self.entries.contains_key(&dependency.media_id) {
            return Err(RelinkSpecError::DuplicateMediaId(dependency.media_id));
        }
        let media_id = dependency.media_id.clone();
        for digest in &dependency.digests {
            match digest.algorithm {
                HashAlgorithm::Sha256 => {
                    self.by_sha256
                        .entry(digest.hex_value.clone())
                        .or_default()
                        .insert(media_id.clone());
                }
                HashAlgorithm::Fnv1a64 => {
                    self.by_fnv1a64
                        .entry(digest.hex_value.clone())
                        .or_default()
                        .insert(media_id.clone());
                }
            }
        }
        let lower_name = dependency.archived_path.file_name.to_ascii_lowercase();
        self.by_file_name_lower
            .entry(lower_name)
            .or_default()
            .insert(media_id.clone());
        if !dependency.track_id.is_empty() {
            self.by_track_id
                .entry(dependency.track_id.clone())
                .or_default()
                .insert(media_id.clone());
        }
        self.entries.insert(media_id, dependency);
        Ok(())
    }

    pub fn lookup_by_digest(&self, algorithm: HashAlgorithm, raw_hex: &str) -> BTreeSet<String> {
        let key = raw_hex.trim().to_ascii_lowercase();
        match algorithm {
            HashAlgorithm::Sha256 => match self.by_sha256.get(&key) {
                Some(ids) => ids.clone(),
                None => BTreeSet::new(),
            },
            HashAlgorithm::Fnv1a64 => match self.by_fnv1a64.get(&key) {
                Some(ids) => ids.clone(),
                None => BTreeSet::new(),
            },
        }
    }

    pub fn lookup_by_file_name(&self, file_name: &str) -> BTreeSet<String> {
        let key = file_name.trim().to_ascii_lowercase();
        match self.by_file_name_lower.get(&key) {
            Some(ids) => ids.clone(),
            None => BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedMediaCandidate {
    pub candidate_id: String,
    pub candidate_path: NormalizedPath,
    pub format: AudioFormatSpec,
    pub digests: Vec<MediaDigest>,
    pub file_size_bytes: u64,
    pub is_offline_stub: bool,
}

impl ScannedMediaCandidate {
    pub fn new(
        candidate_id: &str,
        raw_candidate_path: &str,
        format: AudioFormatSpec,
        digests: Vec<MediaDigest>,
        file_size_bytes: u64,
        is_offline_stub: bool,
    ) -> Result<Self, RelinkSpecError> {
        let trimmed_id = candidate_id.trim();
        if trimmed_id.is_empty() {
            return Err(RelinkSpecError::EmptyCandidateId);
        }
        let candidate_path = normalize_cross_platform_path(raw_candidate_path)?;
        format.validate(trimmed_id)?;
        Ok(Self {
            candidate_id: trimmed_id.to_string(),
            candidate_path,
            format,
            digests,
            file_size_bytes,
            is_offline_stub,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelinkMatchTier {
    FuzzyCandidate,
    ExactDurationAndName,
    ExactHash,
}

impl RelinkMatchTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactHash => "精确哈希匹配",
            Self::ExactDurationAndName => "精确时长与文件名匹配",
            Self::FuzzyCandidate => "模糊候选匹配",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkPolicy {
    pub prefer_sha256_over_fnv1a: bool,
    pub allow_fuzzy_fallback: bool,
    pub fuzzy_min_score_bps: u16,
    pub ambiguity_margin_bps: u16,
    pub duration_tolerance_ms: u64,
    pub require_channel_count_match_for_exact_name: bool,
    pub case_insensitive_filename: bool,
}

impl RelinkPolicy {
    pub fn standard() -> Self {
        Self {
            prefer_sha256_over_fnv1a: true,
            allow_fuzzy_fallback: true,
            fuzzy_min_score_bps: 6_500,
            ambiguity_margin_bps: 150,
            duration_tolerance_ms: 50,
            require_channel_count_match_for_exact_name: true,
            case_insensitive_filename: true,
        }
    }

    pub fn strict_hash_only() -> Self {
        Self {
            prefer_sha256_over_fnv1a: true,
            allow_fuzzy_fallback: false,
            fuzzy_min_score_bps: 9_000,
            ambiguity_margin_bps: 100,
            duration_tolerance_ms: 0,
            require_channel_count_match_for_exact_name: true,
            case_insensitive_filename: true,
        }
    }

    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        if self.fuzzy_min_score_bps == 0 || self.fuzzy_min_score_bps > 10_000 {
            return Err(RelinkSpecError::InvalidPolicyThreshold(
                "模糊匹配最低分阈值必须位于 1 至 10000 基点之间".to_string(),
            ));
        }
        if self.ambiguity_margin_bps > 5_000 {
            return Err(RelinkSpecError::InvalidPolicyThreshold(
                "冲突判定分差容差不能超过 5000 基点".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateScoreBreakdown {
    pub candidate_id: String,
    pub candidate_normalized_path: String,
    pub tier: RelinkMatchTier,
    pub total_score_bps: u16,
    pub matched_algorithm: Option<HashAlgorithm>,
    pub matched_digest_version: Option<String>,
    pub name_score_bps: u16,
    pub path_score_bps: u16,
    pub format_score_bps: u16,
    pub duration_delta_ms: u64,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelinkOutcomeKind {
    Relinked,
    Conflict,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictReason {
    MultipleExactHashCandidates,
    CompetingSameTierScores,
}

impl ConflictReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MultipleExactHashCandidates => "存在多个精确哈希一致的候选文件",
            Self::CompetingSameTierScores => "同层级存在多个高分接近的竞争候选文件",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingMediaPlaceholder {
    pub placeholder_id: String,
    pub media_id: String,
    pub track_id: String,
    pub archived_file_name: String,
    pub archived_normalized_path: String,
    pub archived_format: AudioFormatSpec,
    pub affected_clip_ids: BTreeSet<String>,
    pub reason_summary: String,
    pub suggested_action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaRelinkResolution {
    pub media_id: String,
    pub track_id: String,
    pub outcome: RelinkOutcomeKind,
    pub selected_candidate_id: Option<String>,
    pub selected_tier: Option<RelinkMatchTier>,
    pub ranked_candidates: Vec<CandidateScoreBreakdown>,
    pub conflict_reason: Option<ConflictReason>,
    pub placeholder: Option<MissingMediaPlaceholder>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkAuditSummary {
    pub total_dependencies: usize,
    pub relinked_count: usize,
    pub exact_hash_count: usize,
    pub exact_duration_and_name_count: usize,
    pub fuzzy_candidate_count: usize,
    pub conflict_count: usize,
    pub missing_count: usize,
    pub placeholder_count: usize,
    pub required_unresolved_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackArchiveRelinkAuditReport {
    pub archive_id: String,
    pub summary: RelinkAuditSummary,
    pub resolutions: BTreeMap<String, MediaRelinkResolution>,
    pub conflicts: Vec<MediaRelinkResolution>,
    pub placeholders: Vec<MissingMediaPlaceholder>,
}

impl TrackArchiveRelinkAuditReport {
    pub fn is_clean(&self) -> bool {
        self.summary.conflict_count == 0 && self.summary.missing_count == 0
    }

    pub fn has_blocking_issues(&self) -> bool {
        self.summary.required_unresolved_count > 0
    }

    pub fn render_audit_summary_zh(&self) -> String {
        format!(
            "归档清单 {} 重链审计：总依赖 {}，成功重链 {}（精确哈希 {}、精确时长与文件名 {}、模糊候选 {}），重链冲突 {}，缺失占位 {}，关键未决 {}。",
            self.archive_id,
            self.summary.total_dependencies,
            self.summary.relinked_count,
            self.summary.exact_hash_count,
            self.summary.exact_duration_and_name_count,
            self.summary.fuzzy_candidate_count,
            self.summary.conflict_count,
            self.summary.missing_count,
            self.summary.required_unresolved_count
        )
    }
}

pub fn execute_track_archive_relink(
    index: &TrackArchiveMediaIndex,
    candidates: &[ScannedMediaCandidate],
    policy: &RelinkPolicy,
) -> Result<TrackArchiveRelinkAuditReport, RelinkSpecError> {
    policy.validate()?;

    let mut seen_candidate_ids = BTreeSet::new();
    for candidate in candidates {
        if !seen_candidate_ids.insert(candidate.candidate_id.as_str()) {
            return Err(RelinkSpecError::DuplicateCandidateId(
                candidate.candidate_id.clone(),
            ));
        }
    }

    let mut resolutions = BTreeMap::new();
    let mut conflicts = Vec::new();
    let mut placeholders = Vec::new();

    let mut relinked_count = 0usize;
    let mut exact_hash_count = 0usize;
    let mut exact_duration_and_name_count = 0usize;
    let mut fuzzy_candidate_count = 0usize;
    let mut conflict_count = 0usize;
    let mut missing_count = 0usize;
    let mut required_unresolved_count = 0usize;

    for (media_id, dep) in &index.entries {
        let mut scored: Vec<CandidateScoreBreakdown> = Vec::new();
        for candidate in candidates {
            if candidate.is_offline_stub {
                continue;
            }
            if let Some(score) = evaluate_candidate(dep, candidate, policy) {
                scored.push(score);
            }
        }

        scored.sort_by(|a, b| compare_candidate_scores(a, b, policy.prefer_sha256_over_fnv1a));

        let resolution = decide_resolution(dep, scored, policy);
        match resolution.outcome {
            RelinkOutcomeKind::Relinked => {
                relinked_count = relinked_count.saturating_add(1);
                match resolution.selected_tier {
                    Some(RelinkMatchTier::ExactHash) => {
                        exact_hash_count = exact_hash_count.saturating_add(1);
                    }
                    Some(RelinkMatchTier::ExactDurationAndName) => {
                        exact_duration_and_name_count =
                            exact_duration_and_name_count.saturating_add(1);
                    }
                    Some(RelinkMatchTier::FuzzyCandidate) => {
                        fuzzy_candidate_count = fuzzy_candidate_count.saturating_add(1);
                    }
                    None => {}
                }
            }
            RelinkOutcomeKind::Conflict => {
                conflict_count = conflict_count.saturating_add(1);
                if dep.required {
                    required_unresolved_count = required_unresolved_count.saturating_add(1);
                }
                if let Some(ph) = &resolution.placeholder {
                    placeholders.push(ph.clone());
                }
                conflicts.push(resolution.clone());
            }
            RelinkOutcomeKind::Missing => {
                missing_count = missing_count.saturating_add(1);
                if dep.required {
                    required_unresolved_count = required_unresolved_count.saturating_add(1);
                }
                if let Some(ph) = &resolution.placeholder {
                    placeholders.push(ph.clone());
                }
            }
        }

        resolutions.insert(media_id.clone(), resolution);
    }

    let summary = RelinkAuditSummary {
        total_dependencies: index.entries.len(),
        relinked_count,
        exact_hash_count,
        exact_duration_and_name_count,
        fuzzy_candidate_count,
        conflict_count,
        missing_count,
        placeholder_count: placeholders.len(),
        required_unresolved_count,
    };

    Ok(TrackArchiveRelinkAuditReport {
        archive_id: index.archive_id.clone(),
        summary,
        resolutions,
        conflicts,
        placeholders,
    })
}

fn evaluate_candidate(
    dep: &ArchiveMediaDependency,
    cand: &ScannedMediaCandidate,
    policy: &RelinkPolicy,
) -> Option<CandidateScoreBreakdown> {
    let path_score_bps = relative_path_similarity_bps(&dep.archived_path, &cand.candidate_path);
    let name_exact = if policy.case_insensitive_filename {
        dep.archived_path
            .file_name
            .eq_ignore_ascii_case(&cand.candidate_path.file_name)
    } else {
        dep.archived_path.file_name == cand.candidate_path.file_name
    };
    let name_score_bps = if name_exact {
        10_000
    } else {
        normalized_token_similarity_bps(
            &dep.archived_path.file_stem,
            &cand.candidate_path.file_stem,
        )
    };
    let dep_ms = dep.format.duration_millis();
    let cand_ms = cand.format.duration_millis();
    let duration_delta_ms = dep_ms.abs_diff(cand_ms);
    let format_score_bps = compute_format_score_bps(dep.format, cand.format, duration_delta_ms);

    if let Some((algo, version_tag)) =
        find_best_digest_match(&dep.digests, &cand.digests, policy.prefer_sha256_over_fnv1a)
    {
        let algo_base: u32 = match algo {
            HashAlgorithm::Sha256 => 9_600,
            HashAlgorithm::Fnv1a64 => 9_200,
        };
        let path_bonus = u32::from(path_score_bps) / 50;
        let name_bonus = u32::from(name_score_bps) / 50;
        let total_score_bps = (algo_base + path_bonus + name_bonus).min(10_000) as u16;
        let mut reasons = vec![format!(
            "命中 {} 精确摘要（版本：{}）",
            algo.label_zh(),
            version_tag
        )];
        if path_score_bps >= 8_000 {
            reasons.push("跨平台相对路径高度一致".to_string());
        }
        return Some(CandidateScoreBreakdown {
            candidate_id: cand.candidate_id.clone(),
            candidate_normalized_path: cand.candidate_path.normalized.clone(),
            tier: RelinkMatchTier::ExactHash,
            total_score_bps,
            matched_algorithm: Some(algo),
            matched_digest_version: Some(version_tag),
            name_score_bps,
            path_score_bps,
            format_score_bps,
            duration_delta_ms,
            reasons,
        });
    }

    let exact_duration = dep.format.frame_length == cand.format.frame_length
        && dep.format.sample_rate_hz == cand.format.sample_rate_hz
        || duration_delta_ms == 0;
    let channels_ok = !policy.require_channel_count_match_for_exact_name
        || dep.format.channel_count == cand.format.channel_count;

    if name_exact && exact_duration && channels_ok {
        let total_score_bps = ((u32::from(format_score_bps) * 60
            + u32::from(path_score_bps) * 25
            + u32::from(name_score_bps) * 15)
            / 100)
            .min(9_500) as u16;
        let mut reasons = vec!["文件名与音频时长精确匹配".to_string()];
        if dep.format.sample_rate_hz == cand.format.sample_rate_hz
            && dep.format.frame_length == cand.format.frame_length
        {
            reasons.push("采样率与总采样帧数完全一致".to_string());
        }
        return Some(CandidateScoreBreakdown {
            candidate_id: cand.candidate_id.clone(),
            candidate_normalized_path: cand.candidate_path.normalized.clone(),
            tier: RelinkMatchTier::ExactDurationAndName,
            total_score_bps,
            matched_algorithm: None,
            matched_digest_version: None,
            name_score_bps,
            path_score_bps,
            format_score_bps,
            duration_delta_ms,
            reasons,
        });
    }

    if !policy.allow_fuzzy_fallback {
        return None;
    }

    if duration_delta_ms > policy.duration_tolerance_ms {
        return None;
    }

    let ext_bonus: u32 = if !dep.archived_path.extension.is_empty()
        && dep.archived_path.extension == cand.candidate_path.extension
    {
        500
    } else {
        0
    };
    let weighted = (u32::from(name_score_bps) * 45
        + u32::from(format_score_bps) * 35
        + u32::from(path_score_bps) * 20)
        / 100;
    let total_score_bps = weighted.saturating_add(ext_bonus).min(8_999) as u16;

    if total_score_bps < policy.fuzzy_min_score_bps {
        return None;
    }

    let reasons = vec![
        format!("模糊候选综合评分 {} 基点", total_score_bps),
        format!("时长偏差 {} 毫秒，位于容差范围内", duration_delta_ms),
    ];

    Some(CandidateScoreBreakdown {
        candidate_id: cand.candidate_id.clone(),
        candidate_normalized_path: cand.candidate_path.normalized.clone(),
        tier: RelinkMatchTier::FuzzyCandidate,
        total_score_bps,
        matched_algorithm: None,
        matched_digest_version: None,
        name_score_bps,
        path_score_bps,
        format_score_bps,
        duration_delta_ms,
        reasons,
    })
}

fn find_best_digest_match(
    dep_digests: &[MediaDigest],
    cand_digests: &[MediaDigest],
    prefer_sha256: bool,
) -> Option<(HashAlgorithm, String)> {
    let mut sha256_match: Option<String> = None;
    let mut fnv1a_match: Option<String> = None;

    for dep_d in dep_digests {
        for cand_d in cand_digests {
            if dep_d.algorithm == cand_d.algorithm && dep_d.hex_value == cand_d.hex_value {
                match dep_d.algorithm {
                    HashAlgorithm::Sha256 => {
                        if sha256_match.is_none() {
                            sha256_match = Some(dep_d.version_tag.clone());
                        }
                    }
                    HashAlgorithm::Fnv1a64 => {
                        if fnv1a_match.is_none() {
                            fnv1a_match = Some(dep_d.version_tag.clone());
                        }
                    }
                }
            }
        }
    }

    if prefer_sha256 {
        if let Some(tag) = sha256_match {
            return Some((HashAlgorithm::Sha256, tag));
        }
        if let Some(tag) = fnv1a_match {
            return Some((HashAlgorithm::Fnv1a64, tag));
        }
    } else {
        if let Some(tag) = fnv1a_match {
            return Some((HashAlgorithm::Fnv1a64, tag));
        }
        if let Some(tag) = sha256_match {
            return Some((HashAlgorithm::Sha256, tag));
        }
    }
    None
}

fn compute_format_score_bps(
    archived: AudioFormatSpec,
    candidate: AudioFormatSpec,
    duration_delta_ms: u64,
) -> u16 {
    let mut score: u32 = 0;
    if archived.sample_rate_hz == candidate.sample_rate_hz {
        score += 3_000;
    } else if archived.sample_rate_hz % candidate.sample_rate_hz == 0
        || candidate.sample_rate_hz % archived.sample_rate_hz == 0
    {
        score += 1_500;
    }
    if archived.channel_count == candidate.channel_count {
        score += 3_000;
    }
    if archived.frame_length == candidate.frame_length
        && archived.sample_rate_hz == candidate.sample_rate_hz
    {
        score += 4_000;
    } else if duration_delta_ms == 0 {
        score += 3_500;
    } else if duration_delta_ms <= 20 {
        score += 2_800;
    } else if duration_delta_ms <= 100 {
        score += 1_800;
    }
    score.min(10_000) as u16
}

fn compare_candidate_scores(
    a: &CandidateScoreBreakdown,
    b: &CandidateScoreBreakdown,
    prefer_sha256: bool,
) -> core::cmp::Ordering {
    b.tier
        .cmp(&a.tier)
        .then_with(|| {
            let rank_algo = |algo: Option<HashAlgorithm>| -> u8 {
                match (algo, prefer_sha256) {
                    (Some(HashAlgorithm::Sha256), true) => 2,
                    (Some(HashAlgorithm::Fnv1a64), true) => 1,
                    (Some(HashAlgorithm::Fnv1a64), false) => 2,
                    (Some(HashAlgorithm::Sha256), false) => 1,
                    (None, _) => 0,
                }
            };
            rank_algo(b.matched_algorithm).cmp(&rank_algo(a.matched_algorithm))
        })
        .then_with(|| b.total_score_bps.cmp(&a.total_score_bps))
        .then_with(|| a.duration_delta_ms.cmp(&b.duration_delta_ms))
        .then_with(|| b.path_score_bps.cmp(&a.path_score_bps))
        .then_with(|| a.candidate_id.cmp(&b.candidate_id))
}

fn decide_resolution(
    dep: &ArchiveMediaDependency,
    ranked: Vec<CandidateScoreBreakdown>,
    policy: &RelinkPolicy,
) -> MediaRelinkResolution {
    if ranked.is_empty() {
        let placeholder = build_placeholder(
            dep,
            "未在候选目录中发现满足重链策略的离线媒体文件",
            "请检查外置存储挂载路径或重新导入原始音频素材",
        );
        return MediaRelinkResolution {
            media_id: dep.media_id.clone(),
            track_id: dep.track_id.clone(),
            outcome: RelinkOutcomeKind::Missing,
            selected_candidate_id: None,
            selected_tier: None,
            ranked_candidates: ranked,
            conflict_reason: None,
            placeholder: Some(placeholder),
        };
    }

    let best = &ranked[0];
    if ranked.len() >= 2 {
        let second = &ranked[1];
        if best.tier == second.tier {
            let gap = best.total_score_bps.saturating_sub(second.total_score_bps);
            let is_hash_tie = best.tier == RelinkMatchTier::ExactHash
                && best.matched_algorithm == second.matched_algorithm
                && gap <= policy.ambiguity_margin_bps;
            let is_score_tie =
                best.tier != RelinkMatchTier::ExactHash && gap <= policy.ambiguity_margin_bps;

            if is_hash_tie || is_score_tie {
                let reason = if is_hash_tie {
                    ConflictReason::MultipleExactHashCandidates
                } else {
                    ConflictReason::CompetingSameTierScores
                };
                let placeholder = build_placeholder(
                    dep,
                    &format!(
                        "重链冲突（{}）：候选 {} 与 {} 评分接近，已挂起为占位符等待人工确认",
                        reason.label_zh(),
                        best.candidate_id,
                        second.candidate_id
                    ),
                    "请在媒体重链审计面板中人工指定唯一目标文件",
                );
                return MediaRelinkResolution {
                    media_id: dep.media_id.clone(),
                    track_id: dep.track_id.clone(),
                    outcome: RelinkOutcomeKind::Conflict,
                    selected_candidate_id: None,
                    selected_tier: None,
                    ranked_candidates: ranked,
                    conflict_reason: Some(reason),
                    placeholder: Some(placeholder),
                };
            }
        }
    }

    MediaRelinkResolution {
        media_id: dep.media_id.clone(),
        track_id: dep.track_id.clone(),
        outcome: RelinkOutcomeKind::Relinked,
        selected_candidate_id: Some(best.candidate_id.clone()),
        selected_tier: Some(best.tier),
        ranked_candidates: ranked,
        conflict_reason: None,
        placeholder: None,
    }
}

fn build_placeholder(
    dep: &ArchiveMediaDependency,
    reason_summary: &str,
    suggested_action: &str,
) -> MissingMediaPlaceholder {
    MissingMediaPlaceholder {
        placeholder_id: format!("offline-placeholder::{}", dep.media_id),
        media_id: dep.media_id.clone(),
        track_id: dep.track_id.clone(),
        archived_file_name: dep.archived_path.file_name.clone(),
        archived_normalized_path: dep.archived_path.normalized.clone(),
        archived_format: dep.format,
        affected_clip_ids: dep.clip_ids.clone(),
        reason_summary: reason_summary.to_string(),
        suggested_action: suggested_action.to_string(),
    }
}

#[cfg(test)]
mod tests;
